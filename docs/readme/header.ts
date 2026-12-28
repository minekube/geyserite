// The header: a geyser out of blocks, and the name in the same blocks
import { picture, rect, text, type Theme } from "./svg.ts"

const LETTERS: Record<string, ReadonlyArray<string>> = {
  G: ["01110", "10001", "10000", "10111", "10001", "10001", "01110"],
  E: ["11111", "10000", "10000", "11110", "10000", "10000", "11111"],
  Y: ["10001", "10001", "01010", "00100", "00100", "00100", "00100"],
  S: ["01111", "10000", "10000", "01110", "00001", "00001", "11110"],
  R: ["11110", "10001", "10001", "11110", "10100", "10010", "10001"],
  I: ["111", "010", "010", "010", "010", "010", "111"],
  T: ["11111", "00100", "00100", "00100", "00100", "00100", "00100"]
}

const WIDTH = 960
const HEIGHT = 340
const BLOCK = 10

const COLORS = {
  light: {
    sky: ["#e4f6f6", "#fff4e6"], name: ["#0a6f6b", "#0b8580", "#109c91", "#22b3a6", "#e3a93a", "#dd8428", "#cf5f1b"], text: "#33424a",
    water: ["#ffffff", "#c9f1ee", "#7fd8d1", "#3dbdb3"], opacity: 0.95,
    ground: ["#1fa99b", "#6fd0c0", "#f3d27a", "#e9a24b", "#cf7434", "#a4552b"]
  },
  dark: {
    sky: ["#0b1a26", "#1c1b2b"], name: ["#c9fff6", "#8ff0e4", "#54d9cb", "#2cb9ac", "#f3cf6b", "#f0a24a", "#e8773a"], text: "#c5d3dc",
    water: ["#f2fffd", "#b4efe8", "#5fcfc4", "#2a9d94"], opacity: 0.9,
    ground: ["#24b5a7", "#178a80", "#d9a441", "#c0752f", "#8f4a25", "#5c2f1d"]
  }
} as const

/** Always the same numbers, so that the picture only changes with this file */
const random = (seed: number) => () => {
  seed = (seed * 1664525 + 1013904223) >>> 0
  return seed / 2 ** 32
}

const mix = (from: string, to: string, share: number) => {
  const channel = (color: string, at: number) => parseInt(color.slice(at, at + 2), 16)
  return `#${[1, 3, 5].map((at) => Math.round(channel(from, at) + (channel(to, at) - channel(from, at)) * share).toString(16).padStart(2, "0")).join("")}`
}

export const header = (theme: Theme) => {
  const colors = COLORS[theme.name]
  const next = random(7)
  const body = [
    `<defs><linearGradient id="sky" x1="0" y1="0" x2="0" y2="1"><stop stop-color="${colors.sky[0]}"/><stop offset="1" stop-color="${colors.sky[1]}"/></linearGradient>
<clipPath id="frame"><rect width="${WIDTH}" height="${HEIGHT}" rx="16"/></clipPath></defs>`,
    `<g clip-path="url(#frame)">`,
    rect(0, 0, WIDTH, HEIGHT, "url(#sky)")
  ]

  if (theme.name === "dark") {
    for (let i = 0; i < 46; i++) {
      body.push(rect(Math.floor(next() * WIDTH), Math.floor(next() * 200), 2, 2, "#ffffff", `opacity="${(0.25 + next() * 0.5).toFixed(2)}"`))
    }
  }

  // Terraces of sinter, the mineral this is named after. The pool is at the top of them.
  const middle = 770
  const terraces = [[60, 270], [110, 280], [170, 290], [250, 300], [360, 312], [900, 325]] as const
  terraces.toReversed().forEach(([half, y], index) => {
    const color = colors.ground[terraces.length - 1 - index]!
    for (let x = middle - half; x < middle + half && x < WIDTH; x += BLOCK) {
      if (x + BLOCK < 0) continue
      const edge = Math.min(x - (middle - half), middle + half - BLOCK - x)
      const top = y + (edge < 20 ? Math.floor(next() * 2) * 5 : 0)
      body.push(rect(x, top, BLOCK, HEIGHT - top, mix(color, "#000000", next() * 0.07)))
    }
  })

  // The eruption: a column that opens up into clouds. Each cloud is a circle, [x, y, radius].
  const clouds = [[0, 74, 52], [-52, 62, 34], [54, 58, 38], [-22, 36, 36], [30, 34, 34], [-84, 84, 20], [90, 78, 22], [4, 120, 34]] as const
  for (let y = 262; y >= 0; y -= BLOCK) {
    const height = (262 - y) / 262
    for (let x = middle - 130; x < middle + 130; x += BLOCK) {
      const [across, down] = [x + BLOCK / 2 - middle, y + BLOCK / 2]
      const column = y > 100 ? Math.abs(across) / (12 + 16 * height) : Infinity
      const away = Math.min(column, ...clouds.map(([cx, cy, radius]) => Math.hypot(across - cx, down - cy) / radius))
      // Frayed at the edge, and single drops around it
      if (away > 1 ? away > 1.7 || next() > 0.05 : next() < (away - 0.72) * 2.2) continue
      const shade = Math.min(colors.water.length - 1, Math.floor((Math.min(away, 1) * 0.62 + next() * 0.36) * colors.water.length))
      body.push(rect(x, y, BLOCK, BLOCK, colors.water[shade]!, `opacity="${(colors.opacity * (1 - height * 0.18)).toFixed(2)}"`))
    }
  }

  let x = 48
  for (const letter of "GEYSERITE") {
    const rows = LETTERS[letter]!
    rows.forEach((row, line) =>
      [...row].forEach((cell, column) => {
        if (cell !== "1") return
        const color = mix(colors.name[line]!, "#000000", next() * 0.08)
        body.push(rect(x + column * BLOCK, 88 + line * BLOCK, BLOCK, BLOCK, color))
      })
    )
    x += (rows[0]!.length + 1) * BLOCK
  }
  body.push(
    text(48, 206, "Bedrock players on Java servers.", { size: 27, weight: 600, color: colors.text }),
    text(48, 238, "GeyserMC's Geyser, ported to Rust.", { size: 22, color: colors.text }),
    "</g>"
  )
  return picture(theme, WIDTH, HEIGHT, "Geyserite: Bedrock players on Java servers. GeyserMC's Geyser, ported to Rust.", body)
}
