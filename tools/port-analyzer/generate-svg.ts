export interface PortingStats {
  javaFilesPorted: number;
  javaFilesTotal: number;
  javaTranslators: number;
  portedTranslators: number;
  stubs: number;
  filesToPort: number;
  actionableItems: number;
  rustLoc: number;
  rustTests: number;
  javaLoc: number;
  javaTests: number;
}

export const GIST_ID = "b340d9a85a64d5a26bb396e7bc12f6f4";
export const SVG_FILENAME = "geyserite-porting-progress.svg";

/**
 * Generate the Premium Signature Bento Dashboard
 */
export function generateStatsSVG(stats: PortingStats): string {
  const width = 600;
  const height = 420;
  
  // Calculations
  const percentage = Math.round((stats.javaFilesPorted / stats.javaFilesTotal) * 100);
  const testRatio = Math.round(stats.rustTests / Math.max(1, stats.javaTests));
  const locRatio = (stats.rustLoc / stats.javaLoc).toFixed(1);
  
  // Formatters
  const fmt = (n: number) => new Intl.NumberFormat('en-US', { notation: "compact", maximumFractionDigits: 1 }).format(n);
  const fmtFull = (n: number) => new Intl.NumberFormat('en-US').format(n);
  
  const now = new Date();
  const timestamp = now.toISOString().replace('T', ' ').substring(0, 16) + ' UTC';

  const colors = {
    bg: "#0d1117",
    card: "#161b22",
    border: "#30363d",
    textMain: "#c9d1d9",
    textMuted: "#8b949e",
    green: "#2ea043",
    blue: "#388bfd",
    orange: "#d29922",
    red: "#f85149"
  };

  return `<svg width="${width}" height="${height}" viewBox="0 0 ${width} ${height}" xmlns="http://www.w3.org/2000/svg">
  <defs>
    <style>
      .label { font: 600 11px -apple-system, sans-serif; fill: ${colors.textMuted}; text-transform: uppercase; letter-spacing: 1.2px; }
      .val-huge { font: 800 64px SF Mono, monospace; }
      .val-lg { font: 700 38px SF Mono, monospace; }
      .val-md { font: 600 22px SF Mono, monospace; }
      .desc { font: 400 13px -apple-system, sans-serif; fill: ${colors.textMuted}; }
      .card { fill: ${colors.card}; stroke: ${colors.border}; stroke-width: 1.5; }
    </style>
  </defs>

  <!-- Background -->
  <rect width="${width}" height="${height}" fill="${colors.bg}" rx="16"/>

  <!-- GRID LAYOUT (24px gutter) -->
  <g transform="translate(24, 24)">
    
    <!-- TOP LEFT: COMPLETION (Large Bento) -->
    <g>
      <rect width="360" height="210" rx="24" class="card"/>
      <text x="30" y="45" class="label">Project Completion</text>
      <text x="30" y="115" class="val-huge" fill="${colors.green}">${percentage}%</text>
      
      <g transform="translate(30, 145)">
        <rect width="300" height="12" fill="${colors.bg}" rx="6"/>
        <rect width="${300 * (percentage/100)}" height="12" fill="${colors.green}" rx="6">
          <animate attributeName="width" from="0" to="${300 * (percentage/100)}" dur="1s" fill="freeze"/>
        </rect>
        <text y="40" class="desc" fill="${colors.textMain}">
          <tspan font-weight="600">${fmtFull(stats.javaFilesPorted)}</tspan> of ${fmtFull(stats.javaFilesTotal)} Java files ported
        </text>
      </g>
    </g>

    <!-- TOP RIGHT: QUALITY GAIN (Medium Bento) -->
    <g transform="translate(384, 0)">
      <rect width="168" height="210" rx="24" class="card"/>
      <text x="84" y="45" class="label" text-anchor="middle">Quality Gain</text>
      <text x="84" y="115" class="val-lg" fill="${colors.blue}" text-anchor="middle">${testRatio}x</text>
      <text x="84" y="145" class="desc" text-anchor="middle" font-weight="600" fill="${colors.blue}">More Tests</text>
      
      <g transform="translate(84, 175)">
        <text class="desc" text-anchor="middle">${fmt(stats.rustTests)} Rust Tests</text>
        <text y="16" class="desc" text-anchor="middle" opacity="0.5" font-size="11">vs ${stats.javaTests} Upstream</text>
      </g>
    </g>

    <!-- BOTTOM LEFT: CODEBASE SCALE (Small Bento) -->
    <g transform="translate(0, 234)">
      <rect width="260" height="130" rx="24" class="card"/>
      <text x="30" y="40" class="label">Codebase Scale</text>
      <text x="30" y="85" class="val-md" fill="${colors.textMain}">${fmt(stats.rustLoc)} <tspan class="desc" font-size="14">Rust LOC</tspan></text>
      <text x="30" y="105" class="desc" fill="${colors.blue}">${locRatio}x denser implementation</text>
    </g>

    <!-- BOTTOM RIGHT: DEBT TRACKER (Small Bento) -->
    <g transform="translate(284, 234)">
      <rect width="268" height="130" rx="24" class="card"/>
      <text x="30" y="40" class="label" fill="${colors.orange}">Remaining Debt</text>
      
      <g transform="translate(30, 85)">
        <text class="val-md" fill="${colors.red}">${stats.stubs}</text>
        <text y="22" class="desc">Stubs / TODOs</text>
      </g>
      
      <g transform="translate(145, 85)">
        <text class="val-md" fill="${colors.orange}">${stats.filesToPort}</text>
        <text y="22" class="desc">Unported Files</text>
      </g>
    </g>

    <!-- FOOTER -->
    <text x="276" y="385" class="desc" text-anchor="middle" opacity="0.4" font-size="11">
      Sync: ${timestamp} • tools/port-analyzer • Tracking GeyserMC/Geyser
    </text>
  </g>
</svg>`;
}

/**
 * Upload SVG to GitHub Gist (requires gh CLI)
 */
export async function uploadToGist(svgPath: string, filename: string): Promise<void> {
  try {
    await Bun.$`gh gist edit ${GIST_ID} -f ${filename} ${svgPath}`.quiet();
    console.log(`✅ Uploaded ${filename} to https://gist.github.com/${GIST_ID}`);
  } catch (error) {
    console.error(`⚠️  Failed to upload ${filename} to Gist: ${error}`);
  }
}
