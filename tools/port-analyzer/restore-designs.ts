import { type PortingStats } from "./generate-svg.ts";

const GIST_ID = "b340d9a85a64d5a26bb396e7bc12f6f4";

const STATS: PortingStats = {
  javaFilesPorted: 254,
  javaFilesTotal: 632,
  javaTranslators: 151,
  portedTranslators: 151,
  stubs: 271,
  filesToPort: 378,
  actionableItems: 2094,
  rustLoc: 153901,
  rustTests: 1547,
  javaLoc: 116483,
  javaTests: 40
};

const now = new Date();
const timestamp = now.toISOString().replace('T', ' ').substring(0, 16) + ' UTC';
const fmt = (n: number) => new Intl.NumberFormat('en-US', { notation: "compact", maximumFractionDigits: 1 }).format(n);
const fmtFull = (n: number) => new Intl.NumberFormat('en-US').format(n);
const locRatio = (STATS.rustLoc / STATS.javaLoc).toFixed(1);
const testRatio = Math.round(STATS.rustTests / Math.max(1, STATS.javaTests));
const percentage = Math.round((STATS.javaFilesPorted / STATS.javaFilesTotal) * 100);

/**
 * The "Classic Dashboard" - Horizontal stats grid (Translators, Stubs, Ready)
 */
function designClassic(): string {
  const width = 500;
  const height = 280;
  const barWidth = (percentage / 100) * 360;
  let barColor = "#da3633";
  if (percentage > 60) barColor = "#2ea043";
  else if (percentage > 30) barColor = "#d29922";

  return `<svg width="${width}" height="${height}" xmlns="http://www.w3.org/2000/svg">
  <rect width="${width}" height="${height}" fill="#0d1117" rx="10"/>
  <text x="250" y="35" font-family="-apple-system,sans-serif" font-size="20" font-weight="600" fill="#c9d1d9" text-anchor="middle">Geyserite Porting Progress</text>
  <text x="250" y="60" font-family="-apple-system,sans-serif" font-size="13" fill="#8b949e" text-anchor="middle">Java → Rust Translation</text>
  <rect x="70" y="85" width="360" height="32" fill="#21262d" rx="6"/>
  <rect x="70" y="85" width="${barWidth}" height="32" fill="${barColor}" rx="6"/>
  <text x="250" y="107" font-family="SF Mono,monospace" font-size="16" font-weight="600" fill="#ffffff" text-anchor="middle">${STATS.javaFilesPorted} / ${STATS.javaFilesTotal} files (${percentage}%)</text>
  <g transform="translate(40, 150)">
    <text x="60" y="0" font-family="-apple-system,sans-serif" font-size="12" fill="#8b949e" text-anchor="middle">TRANSLATORS</text>
    <text x="60" y="25" font-family="-apple-system,sans-serif" font-size="18" font-weight="600" fill="#e3b341" text-anchor="middle">${STATS.portedTranslators}/${STATS.javaTranslators}</text>
    <text x="210" y="0" font-family="-apple-system,sans-serif" font-size="12" fill="#8b949e" text-anchor="middle">STUBS</text>
    <text x="210" y="25" font-family="-apple-system,sans-serif" font-size="18" font-weight="600" fill="#f85149" text-anchor="middle">${STATS.stubs}</text>
    <text x="360" y="0" font-family="-apple-system,sans-serif" font-size="12" fill="#8b949e" text-anchor="middle">READY TO PORT</text>
    <text x="360" y="25" font-family="-apple-system,sans-serif" font-size="18" font-weight="600" fill="#3fb950" text-anchor="middle">${STATS.filesToPort}</text>
  </g>
  <line x1="40" y1="210" x2="460" y2="210" stroke="#30363d" stroke-width="1"/>
  <text x="250" y="240" font-family="-apple-system,sans-serif" font-size="11" fill="#6e7681" text-anchor="middle">Last updated: ${timestamp}</text>
</svg>`;
}

/**
 * The "Comparison Dashboard" - Codebase comparison (LOC/Tests) + Debt
 */
function designComparison(): string {
  const width = 520;
  const height = 380;
  const barWidth = (percentage / 100) * 360;
  let barColor = "#da3633";
  if (percentage > 60) barColor = "#2ea043";
  else if (percentage > 30) barColor = "#d29922";

  return `<svg width="${width}" height="${height}" xmlns="http://www.w3.org/2000/svg">
  <rect width="${width}" height="${height}" fill="#0d1117" rx="10"/>
  <text x="260" y="30" font-family="-apple-system,sans-serif" font-size="20" font-weight="600" fill="#c9d1d9" text-anchor="middle">Geyserite Porting Progress</text>
  <rect x="80" y="75" width="360" height="28" fill="#21262d" rx="5"/>
  <rect x="80" y="75" width="${barWidth}" height="28" fill="${barColor}" rx="5"/>
  <text x="260" y="95" font-family="SF Mono,monospace" font-size="15" font-weight="600" fill="#ffffff" text-anchor="middle">${STATS.javaFilesPorted} / ${STATS.javaFilesTotal} files (${percentage}%)</text>
  <text x="260" y="135" font-family="-apple-system,sans-serif" font-size="11" font-weight="600" fill="#8b949e" text-anchor="middle" letter-spacing="1.5">CODEBASE COMPARISON</text>
  <g transform="translate(40, 150)">
    <text x="120" y="0" font-family="-apple-system,sans-serif" font-size="10" fill="#8b949e" text-anchor="middle">LINES OF CODE</text>
    <text x="60" y="20" font-family="-apple-system,sans-serif" font-size="11" fill="#6e7681" text-anchor="end">Rust</text>
    <text x="70" y="20" font-family="SF Mono,monospace" font-size="16" font-weight="600" fill="#58a6ff" text-anchor="start">${fmt(STATS.rustLoc)}</text>
    <text x="120" y="52" font-family="-apple-system,sans-serif" font-size="9" fill="#58a6ff" text-anchor="middle">${locRatio}× more explicit</text>
    <text x="340" y="0" font-family="-apple-system,sans-serif" font-size="10" fill="#8b949e" text-anchor="middle">UNIT TESTS</text>
    <text x="280" y="20" font-family="-apple-system,sans-serif" font-size="11" fill="#6e7681" text-anchor="end">Rust</text>
    <text x="290" y="20" font-family="SF Mono,monospace" font-size="16" font-weight="600" fill="#3fb950" text-anchor="start">${fmt(STATS.rustTests)}</text>
    <text x="340" y="52" font-family="-apple-system,sans-serif" font-size="9" fill="#3fb950" text-anchor="middle">${testRatio}× better coverage</text>
  </g>
  <line x1="40" y1="225" x2="480" y2="225" stroke="#30363d" stroke-width="1"/>
  <text x="260" y="245" font-family="-apple-system,sans-serif" font-size="11" font-weight="600" fill="#8b949e" text-anchor="middle" letter-spacing="1.5">WORK REMAINING (GOAL: 0)</text>
  <g transform="translate(50, 265)">
    <text x="70" y="0" font-family="-apple-system,sans-serif" font-size="9" fill="#6e7681" text-anchor="middle">FILES TO PORT</text>
    <text x="70" y="18" font-family="SF Mono,monospace" font-size="17" font-weight="600" fill="#d29922" text-anchor="middle">${STATS.filesToPort}</text>
    <text x="210" y="0" font-family="-apple-system,sans-serif" font-size="9" fill="#6e7681" text-anchor="middle">STUBS</text>
    <text x="210" y="18" font-family="SF Mono,monospace" font-size="17" font-weight="600" fill="#d29922" text-anchor="middle">${STATS.stubs}</text>
    <text x="350" y="0" font-family="-apple-system,sans-serif" font-size="9" fill="#6e7681" text-anchor="middle">ACTIONABLE ITEMS</text>
    <text x="350" y="18" font-family="SF Mono,monospace" font-size="17" font-weight="600" fill="#d29922" text-anchor="middle">${fmt(STATS.actionableItems)}</text>
  </g>
  <line x1="40" y1="315" x2="480" y2="315" stroke="#30363d" stroke-width="1"/>
  <text x="260" y="338" font-family="-apple-system,sans-serif" font-size="10" fill="#6e7681" text-anchor="middle">Last updated: ${timestamp}</text>
</svg>`;
}

async function main() {
  const variants = [
    { name: "design-classic-dashboard.svg", svg: designClassic() },
    { name: "design-comparison-dashboard.svg", svg: designComparison() },
  ];

  for (const v of variants) {
    const path = `/tmp/${v.name}`;
    await Bun.write(path, v.svg);
    await Bun.$`gh gist edit ${GIST_ID} -a ${path}`.quiet();
    console.log(`✅ Restored ${v.name}`);
  }
}

main();
