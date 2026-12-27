//! A collector for OpenTelemetry that remembers what it gets
//!
//! It reads the messages with those of the official crate, so it notices if Geyserite writes them in another way.

use std::collections::BTreeMap;
use std::io::Read;
use std::net::SocketAddr;
use std::sync::atomic::{AtomicU16, AtomicU64, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use anyhow::{bail, ensure, Context, Result};
use flate2::read::GzDecoder;
use opentelemetry_proto::tonic::collector::logs::v1::ExportLogsServiceRequest;
use opentelemetry_proto::tonic::collector::metrics::v1::ExportMetricsServiceRequest;
use opentelemetry_proto::tonic::collector::trace::v1::{
    ExportTracePartialSuccess, ExportTraceServiceRequest, ExportTraceServiceResponse,
};
use opentelemetry_proto::tonic::common::v1::any_value::Value as AnyValue;
use opentelemetry_proto::tonic::common::v1::KeyValue;
use opentelemetry_proto::tonic::metrics::v1::metric::Data;
use opentelemetry_proto::tonic::metrics::v1::number_data_point::Value as Number;
use parking_lot::{Mutex, MutexGuard};
use prost::Message;
use serde_json::Value;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::time::{sleep, timeout};

const PATIENCE: Duration = Duration::from_secs(30);

pub type Attributes = BTreeMap<String, Value>;

/// The value of a metric for some labels
#[derive(Debug, Clone, PartialEq)]
pub struct Point {
    /// Of a histogram it is the sum
    pub value: f64,
    /// How often something was measured, only of a histogram
    pub count: Option<u64>,
    pub only_grows: bool,
}

#[derive(Debug, Clone)]
pub struct Span {
    pub name: String,
    pub trace: Vec<u8>,
    pub id: Vec<u8>,
    pub parent: Vec<u8>,
    /// In nanoseconds since 1970
    pub time: (u64, u64),
    pub failed: bool,
    pub attributes: Attributes,
}

#[derive(Debug, Clone)]
pub struct Record {
    pub name: String,
    pub trace: Vec<u8>,
    pub attributes: Attributes,
}

/// Everything the collector got so far
#[derive(Debug, Default)]
pub struct Collected {
    /// The newest points by the name of their metric and their labels
    pub points: BTreeMap<(String, Vec<(String, String)>), Point>,
    pub spans: Vec<Span>,
    pub records: Vec<Record>,
    /// Who sent it
    pub resource: Attributes,
    /// The head of each request
    pub heads: Vec<String>,
    /// The bodies, as they were before compression
    pub bodies: Vec<Vec<u8>>,
}

impl Collected {
    /// The value of a metric for exactly these labels
    pub fn value(&self, name: &str, labels: &[(&str, &str)]) -> Option<f64> {
        self.point(name, labels).map(|point| point.value)
    }

    pub fn point(&self, name: &str, labels: &[(&str, &str)]) -> Option<&Point> {
        let mut labels: Vec<_> = labels.iter().map(|(name, value)| ((*name).to_owned(), (*value).to_owned())).collect();
        labels.sort();
        self.points.get(&(name.to_owned(), labels))
    }

    /// Whether a text is anywhere in what was sent
    pub fn contains(&self, text: &str) -> bool {
        self.bodies.iter().any(|body| body.windows(text.len()).any(|part| part == text.as_bytes()))
    }

    fn add(&mut self, path: &str, body: &[u8]) -> Result<()> {
        match path {
            "/v1/metrics" => {
                for of_resource in ExportMetricsServiceRequest::decode(body)?.resource_metrics {
                    self.resource = attributes(of_resource.resource.context("no resource")?.attributes)?;
                    for metric in of_resource.scope_metrics.into_iter().flat_map(|scope| scope.metrics) {
                        ensure!(
                            !metric.unit.is_empty() && !metric.description.is_empty(),
                            "{} is not described",
                            metric.name
                        );
                        self.add_metric(&metric.name, metric.data.context("a metric without data")?)?;
                    }
                }
            }
            "/v1/traces" => {
                for of_resource in ExportTraceServiceRequest::decode(body)?.resource_spans {
                    for span in of_resource.scope_spans.into_iter().flat_map(|scope| scope.spans) {
                        self.spans.push(Span {
                            name: span.name,
                            trace: span.trace_id,
                            id: span.span_id,
                            parent: span.parent_span_id,
                            time: (span.start_time_unix_nano, span.end_time_unix_nano),
                            failed: span.status.is_some_and(|status| status.code == 2),
                            attributes: attributes(span.attributes)?,
                        });
                    }
                }
            }
            "/v1/logs" => {
                for of_resource in ExportLogsServiceRequest::decode(body)?.resource_logs {
                    for record in of_resource.scope_logs.into_iter().flat_map(|scope| scope.log_records) {
                        ensure!(record.time_unix_nano > 0 && record.body.is_some(), "an empty record");
                        self.records.push(Record {
                            name: record.event_name,
                            trace: record.trace_id,
                            attributes: attributes(record.attributes)?,
                        });
                    }
                }
            }
            other => bail!("nothing is at {other}"),
        }
        Ok(())
    }

    fn add_metric(&mut self, name: &str, data: Data) -> Result<()> {
        const CUMULATIVE: i32 = 2;
        let mut points = Vec::new();
        match data {
            Data::Sum(sum) => {
                ensure!(sum.aggregation_temporality == CUMULATIVE, "{name} is not cumulative");
                for point in sum.data_points {
                    let value = match point.value.context("a point without a value")? {
                        Number::AsDouble(value) => value,
                        Number::AsInt(value) => value as f64,
                    };
                    ensure!(0 < point.start_time_unix_nano && point.start_time_unix_nano <= point.time_unix_nano);
                    points.push((point.attributes, Point { value, count: None, only_grows: sum.is_monotonic }));
                }
            }
            Data::Histogram(histogram) => {
                ensure!(histogram.aggregation_temporality == CUMULATIVE, "{name} is not cumulative");
                for point in histogram.data_points {
                    ensure!(point.bucket_counts.len() == point.explicit_bounds.len() + 1, "{name} has wrong bounds");
                    ensure!(point.bucket_counts.iter().sum::<u64>() == point.count, "{name} has a wrong count");
                    let value = point.sum.context("no sum")?;
                    points.push((point.attributes, Point { value, count: Some(point.count), only_grows: true }));
                }
            }
            _ => bail!("{name} is neither a sum nor a histogram"),
        }
        for (labels, point) in points {
            let labels = attributes(labels)?.into_iter().map(|(name, value)| match value {
                Value::String(value) => Ok((name, value)),
                other => bail!("the label {name} is {other}"),
            });
            self.points.insert((name.to_owned(), labels.collect::<Result<_>>()?), point);
        }
        Ok(())
    }
}

fn attributes(list: Vec<KeyValue>) -> Result<Attributes> {
    let mut attributes = Attributes::new();
    for KeyValue { key, value, .. } in list {
        let value = match value.and_then(|value| value.value).with_context(|| format!("{key} has no value"))? {
            AnyValue::StringValue(value) => value.into(),
            AnyValue::BoolValue(value) => value.into(),
            AnyValue::IntValue(value) => value.into(),
            AnyValue::DoubleValue(value) => value.into(),
            other => bail!("{key} is {other:?}"),
        };
        ensure!(attributes.insert(key.clone(), value).is_none(), "{key} is there twice");
    }
    Ok(attributes)
}

#[derive(Default)]
struct Shared {
    collected: Mutex<Collected>,
    /// What was wrong with a request
    problem: Mutex<Option<String>>,
    connections: AtomicUsize,
    /// The status it answers with, or 0 to never answer
    answer: AtomicU16,
    /// How many points, spans or records of each request it says that it doesn't want
    rejects: AtomicU64,
}

/// Listens until it is dropped
pub struct Collector {
    pub address: SocketAddr,
    shared: Arc<Shared>,
    task: tokio::task::JoinHandle<()>,
}

/// For [`Collector::answer_with`]: takes everything and says nothing
pub const NOTHING: u16 = 0;

impl Collector {
    pub async fn start() -> Result<Self> {
        let listener = TcpListener::bind("127.0.0.1:0").await?;
        let address = listener.local_addr()?;
        let shared = Arc::new(Shared { answer: AtomicU16::new(200), ..Default::default() });
        let task = tokio::spawn({
            let shared = shared.clone();
            async move {
                while let Ok((stream, _)) = listener.accept().await {
                    shared.connections.fetch_add(1, Ordering::Relaxed);
                    let shared = shared.clone();
                    tokio::spawn(async move {
                        if let Err(error) = serve(stream, &shared).await {
                            shared.problem.lock().get_or_insert(format!("{error:#}"));
                        }
                    });
                }
            }
        });
        Ok(Self { address, shared, task })
    }

    /// What to write into the config
    pub fn endpoint(&self) -> String {
        format!("http://{}", self.address)
    }

    /// The status of the next answers, or [`NOTHING`]
    pub fn answer_with(&self, status: u16) {
        self.shared.answer.store(status, Ordering::Relaxed);
    }

    /// Takes the next requests, but says that it doesn't want so many of the things in them.
    pub fn reject(&self, count: u64) {
        self.shared.rejects.store(count, Ordering::Relaxed);
    }

    /// How many connections there were
    pub fn connections(&self) -> usize {
        self.shared.connections.load(Ordering::Relaxed)
    }

    pub fn collected(&self) -> MutexGuard<'_, Collected> {
        self.shared.collected.lock()
    }

    /// Waits until something has arrived. `what` completes the sentence "The collector waits for ..."
    pub async fn until<T>(&self, what: &str, find: impl Fn(&Collected) -> Option<T>) -> Result<T> {
        let found = timeout(PATIENCE, async {
            loop {
                let problem = self.shared.problem.lock().clone();
                if let Some(problem) = problem {
                    bail!("a request is wrong: {problem}");
                }
                let found = find(&self.collected());
                if let Some(found) = found {
                    return Ok(found);
                }
                sleep(Duration::from_millis(20)).await;
            }
        });
        found
            .await
            .with_context(|| format!("the collector waits for {what}, but only has {:#?}", self.collected().points))?
    }
}

impl Drop for Collector {
    fn drop(&mut self) {
        self.task.abort();
    }
}

/// Reads on. Whoever gives up in the middle of a request isn't wrong.
async fn has_more(stream: &mut TcpStream, received: &mut Vec<u8>) -> bool {
    stream.read_buf(received).await.is_ok_and(|size| size > 0)
}

/// Answers the requests of one connection
async fn serve(mut stream: TcpStream, shared: &Shared) -> Result<()> {
    let mut received = Vec::new();
    loop {
        let end = loop {
            if let Some(end) = received.windows(4).position(|part| part == b"\r\n\r\n") {
                break end;
            }
            if !has_more(&mut stream, &mut received).await {
                return Ok(());
            }
        };
        let head = String::from_utf8(received[..end].to_vec())?;
        let mut lines = head.lines();
        let path = match *lines.next().context("no request")?.split(' ').collect::<Vec<_>>() {
            ["POST", path, "HTTP/1.1"] => path.to_owned(),
            _ => bail!("it begins with {head}"),
        };
        let headers: BTreeMap<_, _> = lines
            .filter_map(|line| line.split_once(':'))
            .map(|(name, value)| (name.to_ascii_lowercase(), value.trim().to_owned()))
            .collect();
        ensure!(headers.get("content-type").is_some_and(|it| it == "application/x-protobuf"), "it is {headers:?}");
        let length: usize = headers.get("content-length").context("no length")?.parse()?;
        received.drain(..end + 4);
        while received.len() < length {
            if !has_more(&mut stream, &mut received).await {
                return Ok(());
            }
        }
        let mut body: Vec<u8> = received.drain(..length).collect();
        if headers.get("content-encoding").is_some_and(|it| it == "gzip") {
            let mut whole = Vec::new();
            GzDecoder::new(&body[..]).read_to_end(&mut whole)?;
            body = whole;
        }
        let answer = shared.answer.load(Ordering::Relaxed);
        if answer == NOTHING {
            // Until the other side has enough
            while has_more(&mut stream, &mut received).await {}
            return Ok(());
        }
        if answer == 200 {
            let mut collected = shared.collected.lock();
            collected.add(&path, &body).with_context(|| format!("for {path}"))?;
            collected.heads.push(head);
            collected.bodies.push(body);
        }
        // The messages for all three signals are the same
        let partial_success = match shared.rejects.load(Ordering::Relaxed) as i64 {
            0 => None,
            rejected_spans => {
                Some(ExportTracePartialSuccess { rejected_spans, error_message: "They are too old".into() })
            }
        };
        let body = ExportTraceServiceResponse { partial_success }.encode_to_vec();
        let head = format!("HTTP/1.1 {answer} Answer\r\nContent-Length: {}\r\n\r\n", body.len());
        stream.write_all(&[head.as_bytes(), &body].concat()).await?;
    }
}
