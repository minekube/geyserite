/**
 * HTML report generator for packet timeline diffs
 */

import type { DiffResult, PacketEntry } from "./types.js";

export function generateHTMLReport(
  result: DiffResult,
  packets1: PacketEntry[],
  packets2: PacketEntry[]
): string {
  const timestamp = new Date().toISOString();

  return `<!DOCTYPE html>
<html lang="en">
<head>
  <meta charset="UTF-8">
  <meta name="viewport" content="width=device-width, initial-scale=1.0">
  <title>Packet Timeline Diff Report</title>
  <style>
    * { margin: 0; padding: 0; box-sizing: border-box; }
    body {
      font-family: -apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, monospace;
      padding: 20px;
      background: #1e1e1e;
      color: #d4d4d4;
    }
    .container { max-width: 1400px; margin: 0 auto; }
    h1 { margin-bottom: 20px; color: #4ec9b0; }
    .summary {
      background: #252526;
      padding: 20px;
      border-radius: 8px;
      margin-bottom: 30px;
      border-left: 4px solid #007acc;
    }
    .summary h2 { margin-bottom: 15px; font-size: 18px; }
    .summary .stat { margin: 8px 0; }
    .summary .stat strong { color: #4ec9b0; }
    .match { color: #4ec9b0; }
    .divergence { color: #f48771; }
    .warning { color: #dcdcaa; }

    .comparison {
      display: grid;
      grid-template-columns: 1fr 1fr;
      gap: 20px;
      margin-bottom: 30px;
    }
    .timeline {
      background: #252526;
      padding: 20px;
      border-radius: 8px;
    }
    .timeline h3 {
      margin-bottom: 15px;
      color: #4ec9b0;
      border-bottom: 2px solid #007acc;
      padding-bottom: 10px;
    }
    .packet {
      background: #2d2d30;
      padding: 12px;
      margin: 8px 0;
      border-radius: 4px;
      border-left: 3px solid #007acc;
    }
    .packet.missing { border-left-color: #f48771; background: #3d2d2d; }
    .packet.extra { border-left-color: #dcdcaa; background: #3d3d2d; }
    .packet.mismatch { border-left-color: #ce9178; background: #3d2d2f; }
    .packet-header {
      display: flex;
      justify-content: space-between;
      margin-bottom: 8px;
    }
    .packet-name { font-weight: bold; color: #dcdcaa; }
    .packet-id { color: #9cdcfe; font-size: 12px; }
    .packet-meta {
      font-size: 12px;
      color: #808080;
      margin-bottom: 6px;
    }
    .packet-details {
      font-size: 12px;
      color: #ce9178;
    }
    .diff-details {
      margin-top: 10px;
      padding: 10px;
      background: #1e1e1e;
      border-radius: 4px;
    }
    .diff-field {
      margin: 6px 0;
      padding: 6px;
      background: #2d2d30;
      border-radius: 3px;
    }
    .diff-field strong { color: #f48771; }
    .diff-value { color: #9cdcfe; margin-left: 10px; }

    .filter-bar {
      background: #252526;
      padding: 15px;
      border-radius: 8px;
      margin-bottom: 20px;
      display: flex;
      gap: 15px;
      align-items: center;
    }
    .filter-bar label { color: #808080; }
    .filter-bar input[type="text"] {
      padding: 6px 12px;
      background: #3c3c3c;
      border: 1px solid #007acc;
      border-radius: 4px;
      color: #d4d4d4;
      flex: 1;
    }
    .filter-bar input[type="checkbox"] {
      margin-left: 10px;
    }
  </style>
</head>
<body>
  <div class="container">
    <h1>Packet Timeline Diff Report</h1>
    <p style="color: #808080; margin-bottom: 20px;">Generated: ${timestamp}</p>

    <div class="summary">
      <h2>Summary</h2>
      <div class="stat">
        <strong>File 1 packets:</strong> ${result.summary.totalPackets.file1}
      </div>
      <div class="stat">
        <strong>File 2 packets:</strong> ${result.summary.totalPackets.file2}
      </div>
      <div class="stat">
        <strong>Matching packets:</strong> <span class="match">${result.summary.matchingPackets}</span>
      </div>
      <div class="stat">
        <strong>Total differences:</strong> <span class="${result.differences.length > 0 ? 'divergence' : 'match'}">${result.differences.length}</span>
      </div>
      ${
        result.divergenceIndex !== null
          ? `<div class="stat"><strong>First divergence at:</strong> <span class="divergence">Packet #${result.divergenceIndex}</span></div>`
          : '<div class="stat match"><strong>✓ Timelines match perfectly</strong></div>'
      }
    </div>

    ${result.summary.firstDivergence ? generateFirstDivergence(result.summary.firstDivergence) : ''}

    <div class="filter-bar">
      <label>Filter:</label>
      <input type="text" id="packetFilter" placeholder="Search packets by name, ID, or state..." />
      <label><input type="checkbox" id="showOnlyDiffs" /> Show only differences</label>
    </div>

    <div class="comparison">
      <div class="timeline">
        <h3>File 1 Timeline</h3>
        ${generatePacketList(packets1, result, 1)}
      </div>
      <div class="timeline">
        <h3>File 2 Timeline</h3>
        ${generatePacketList(packets2, result, 2)}
      </div>
    </div>
  </div>

  <script>
    // Filter functionality
    const filterInput = document.getElementById('packetFilter');
    const showOnlyDiffs = document.getElementById('showOnlyDiffs');

    function applyFilters() {
      const filterText = filterInput.value.toLowerCase();
      const onlyDiffs = showOnlyDiffs.checked;
      const packets = document.querySelectorAll('.packet');

      packets.forEach(packet => {
        const text = packet.textContent.toLowerCase();
        const isDiff = packet.classList.contains('missing') ||
                      packet.classList.contains('extra') ||
                      packet.classList.contains('mismatch');

        const matchesFilter = !filterText || text.includes(filterText);
        const matchesDiff = !onlyDiffs || isDiff;

        packet.style.display = (matchesFilter && matchesDiff) ? 'block' : 'none';
      });
    }

    filterInput.addEventListener('input', applyFilters);
    showOnlyDiffs.addEventListener('change', applyFilters);
  </script>
</body>
</html>`;
}

function generateFirstDivergence(div: any): string {
  return `
    <div class="summary" style="border-left-color: #f48771;">
      <h2>First Divergence (Packet #${div.index})</h2>
      <div style="display: grid; grid-template-columns: 1fr 1fr; gap: 20px; margin-top: 15px;">
        <div>
          <strong>File 1:</strong>
          <div class="packet-meta">${div.packet1.name} (ID ${div.packet1.id}) - ${div.packet1.dir} ${div.packet1.proto}</div>
        </div>
        <div>
          <strong>File 2:</strong>
          <div class="packet-meta">${div.packet2.name} (ID ${div.packet2.id}) - ${div.packet2.dir} ${div.packet2.proto}</div>
        </div>
      </div>
      <div class="diff-details">
        <strong>Differences:</strong>
        ${div.differences.map((d: any) => `
          <div class="diff-field">
            <strong>${d.field}:</strong>
            <span class="diff-value">File1: ${JSON.stringify(d.value1)}</span> →
            <span class="diff-value">File2: ${JSON.stringify(d.value2)}</span>
          </div>
        `).join('')}
      </div>
    </div>
  `;
}

function generatePacketList(packets: PacketEntry[], result: DiffResult, fileNum: 1 | 2): string {
  return packets
    .map((packet, index) => {
      const diff = result.differences.find((d) => d.index === index);
      let cssClass = '';
      let diffDetails = '';

      if (diff) {
        if (diff.type === 'missing' && fileNum === 2) {
          cssClass = 'missing';
          diffDetails = '<div class="packet-details">Missing in this file</div>';
        } else if (diff.type === 'extra' && fileNum === 2) {
          cssClass = 'extra';
          diffDetails = '<div class="packet-details">Extra (not in file 1)</div>';
        } else if (diff.type === 'mismatch') {
          cssClass = 'mismatch';
          diffDetails = `<div class="packet-details">Differs in: ${diff.fields?.join(', ')}</div>`;
        }
      }

      return `
        <div class="packet ${cssClass}" data-index="${index}">
          <div class="packet-header">
            <span class="packet-name">${packet.name}</span>
            <span class="packet-id">ID ${packet.id}</span>
          </div>
          <div class="packet-meta">
            ${packet.dir} • ${packet.proto} • ${packet.state} • ${packet.size}B • ${(packet.ts / 1000).toFixed(2)}ms
          </div>
          ${diffDetails}
        </div>
      `;
    })
    .join('');
}
