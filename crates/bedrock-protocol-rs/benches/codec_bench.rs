//! Benchmarks for Bedrock protocol codec operations
//!
//! Run with: cargo bench -p bedrock-protocol-rs

#![expect(clippy::unwrap_used, reason = "it is a benchmark")]

use std::hint::black_box;

use bedrock_protocol_rs::network::PacketCodec;
use bedrock_protocol_rs::packet::{SetTimePacket, SetTitlePacket, TextPacket, VersionedPacket};
use bedrock_protocol_rs::types::{VarIntRead, VarIntWrite};
use bytes::{BufMut, Bytes, BytesMut};
use criterion::{criterion_group, criterion_main, Criterion, Throughput};

fn varint_write_benchmark(c: &mut Criterion) {
    let mut group = c.benchmark_group("varint_write");
    group.throughput(Throughput::Elements(1));

    group.bench_function("small_value", |b| {
        let mut buf = BytesMut::with_capacity(16);
        b.iter(|| {
            buf.clear();
            buf.write_var_int(black_box(42));
        });
    });

    group.bench_function("medium_value", |b| {
        let mut buf = BytesMut::with_capacity(16);
        b.iter(|| {
            buf.clear();
            buf.write_var_int(black_box(16383));
        });
    });

    group.bench_function("large_value", |b| {
        let mut buf = BytesMut::with_capacity(16);
        b.iter(|| {
            buf.clear();
            buf.write_var_int(black_box(i32::MAX));
        });
    });

    group.finish();
}

fn varint_read_benchmark(c: &mut Criterion) {
    let mut group = c.benchmark_group("varint_read");
    group.throughput(Throughput::Elements(1));

    // Pre-encode values
    let mut small_buf = BytesMut::new();
    small_buf.write_var_int(42);
    let small_bytes = small_buf.freeze();

    let mut medium_buf = BytesMut::new();
    medium_buf.write_var_int(16383);
    let medium_bytes = medium_buf.freeze();

    let mut large_buf = BytesMut::new();
    large_buf.write_var_int(i32::MAX);
    let large_bytes = large_buf.freeze();

    group.bench_function("small_value", |b| {
        b.iter(|| {
            let mut buf = small_bytes.clone();
            black_box(buf.read_var_int().unwrap())
        });
    });

    group.bench_function("medium_value", |b| {
        b.iter(|| {
            let mut buf = medium_bytes.clone();
            black_box(buf.read_var_int().unwrap())
        });
    });

    group.bench_function("large_value", |b| {
        b.iter(|| {
            let mut buf = large_bytes.clone();
            black_box(buf.read_var_int().unwrap())
        });
    });

    group.finish();
}

fn packet_serialize_benchmark(c: &mut Criterion) {
    let mut group = c.benchmark_group("packet_serialize");

    // SetTimePacket - simple packet with one VarInt
    let set_time = SetTimePacket::new(12000);
    group.bench_function("set_time", |b| {
        let mut buf = BytesMut::with_capacity(64);
        b.iter(|| {
            buf.clear();
            set_time.serialize(&mut buf, 291).unwrap();
            black_box(&buf);
        });
    });

    // SetTitlePacket - moderate complexity with strings and version gating
    let set_title = SetTitlePacket {
        title_type: bedrock_protocol_rs::packet::TitleType::Title,
        text: "Hello World".to_string(),
        fade_in_time: 10,
        stay_time: 70,
        fade_out_time: 20,
        xuid: "123456".to_string(),
        platform_online_id: "test".to_string(),
        filtered_title_text: "Hello World".to_string(),
    };
    group.bench_function("set_title", |b| {
        let mut buf = BytesMut::with_capacity(256);
        b.iter(|| {
            buf.clear();
            set_title.serialize(&mut buf, 2169).unwrap();
            black_box(&buf);
        });
    });

    // TextPacket - complex packet with conditional fields
    let text = TextPacket {
        text_type: bedrock_protocol_rs::packet::TextType::Chat,
        needs_translation: false,
        source_name: "Player".to_string(),
        message: "Hello everyone!".to_string(),
        parameters: vec![],
        xuid: "12345".to_string(),
        platform_chat_id: String::new(),
        filtered_message: "Hello everyone!".to_string(),
        ..Default::default()
    };
    group.bench_function("text", |b| {
        let mut buf = BytesMut::with_capacity(512);
        b.iter(|| {
            buf.clear();
            text.serialize(&mut buf, 2169).unwrap();
            black_box(&buf);
        });
    });

    group.finish();
}

fn packet_deserialize_benchmark(c: &mut Criterion) {
    let mut group = c.benchmark_group("packet_deserialize");

    // Pre-serialize packets
    let set_time = SetTimePacket::new(12000);
    let mut set_time_buf = BytesMut::new();
    set_time.serialize(&mut set_time_buf, 291).unwrap();
    let set_time_bytes = set_time_buf.freeze();

    let set_title = SetTitlePacket {
        title_type: bedrock_protocol_rs::packet::TitleType::Title,
        text: "Hello World".to_string(),
        fade_in_time: 10,
        stay_time: 70,
        fade_out_time: 20,
        xuid: "123456".to_string(),
        platform_online_id: "test".to_string(),
        filtered_title_text: "Hello World".to_string(),
    };
    let mut set_title_buf = BytesMut::new();
    set_title.serialize(&mut set_title_buf, 2169).unwrap();
    let set_title_bytes = set_title_buf.freeze();

    let text = TextPacket {
        text_type: bedrock_protocol_rs::packet::TextType::Chat,
        needs_translation: false,
        source_name: "Player".to_string(),
        message: "Hello everyone!".to_string(),
        parameters: vec![],
        xuid: "12345".to_string(),
        platform_chat_id: String::new(),
        filtered_message: "Hello everyone!".to_string(),
        ..Default::default()
    };
    let mut text_buf = BytesMut::new();
    text.serialize(&mut text_buf, 2169).unwrap();
    let text_bytes = text_buf.freeze();

    group.bench_function("set_time", |b| {
        b.iter(|| {
            let mut buf = set_time_bytes.clone();
            black_box(SetTimePacket::deserialize(&mut buf, 291).unwrap())
        });
    });

    group.bench_function("set_title", |b| {
        b.iter(|| {
            let mut buf = set_title_bytes.clone();
            black_box(SetTitlePacket::deserialize(&mut buf, 2169).unwrap())
        });
    });

    group.bench_function("text", |b| {
        b.iter(|| {
            let mut buf = text_bytes.clone();
            black_box(TextPacket::deserialize(&mut buf, 2169).unwrap())
        });
    });

    group.finish();
}

/// What one player sends or gets at once, compressed
fn batch_benchmark(c: &mut Criterion) {
    let mut group = c.benchmark_group("batch");
    for (name, packets) in [("small", 20), ("large", 1000)] {
        let packets: Vec<Bytes> = (0..packets)
            .map(|time| {
                let mut buf = BytesMut::new();
                SetTimePacket { time }.serialize(&mut buf, 924).unwrap();
                buf.write_var_int(time.wrapping_mul(7919));
                buf.put_bytes(time as u8, 12);
                buf.freeze()
            })
            .collect();
        let codec = PacketCodec::new();
        let batch = codec.encode_batch(&packets).unwrap();
        group.throughput(Throughput::Bytes(packets.iter().map(|packet| packet.len() as u64).sum()));
        group.bench_function(format!("{name}_encode"), |b| b.iter(|| codec.encode_batch(black_box(&packets))));
        group.bench_function(format!("{name}_decode"), |b| b.iter(|| codec.decode_batch(black_box(batch.clone()))));
    }
    group.finish();
}

criterion_group!(
    benches,
    varint_write_benchmark,
    varint_read_benchmark,
    packet_serialize_benchmark,
    packet_deserialize_benchmark,
    batch_benchmark,
);
criterion_main!(benches);
