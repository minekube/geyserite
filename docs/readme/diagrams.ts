// How a packet gets through, and which Java files have a counterpart
import { picture, rect, text, WIDTH, type Theme } from "./svg.ts"

export const howItWorks = (theme: Theme) => {
  const [accent] = theme.series
  const box = (y: number, height: number, name: string, detail: string) => [
    rect(40, y, WIDTH - 80, height, theme.card, `rx="10" stroke="${theme.line}"`),
    text(WIDTH / 2, y + 32, name, { size: 21, weight: 600, anchor: "middle" }),
    text(WIDTH / 2, y + 57, detail, { size: 17, color: theme.muted, anchor: "middle" })
  ]
  // Both ways, with what is spoken in between
  const way = (y: number, spoken: string) => [
    `<path d="M150 ${y}v38m-6 -7l6 7l6 -7M174 ${y + 38}v-38m-6 7l6 -7l6 7" fill="none" stroke="${theme.muted}" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>`,
    text(200, y + 26, spoken, { size: 17, color: theme.muted })
  ]
  const part = (y: number, name: string, crate: string) => [
    rect(64, y, WIDTH - 128, 60, theme.surface, `rx="8" stroke="${theme.line}"`),
    rect(64, y + 12, 4, 36, accent),
    text(84, y + 26, name, { size: 18, weight: 600 }),
    text(84, y + 48, crate, { size: 16, color: theme.muted })
  ]
  return picture(theme, WIDTH, 588, "Bedrock players connect to Geyserite, which translates every packet for the Java server and back", [
    ...box(1, 74, "Bedrock Edition", "Phones, tablets, consoles, Windows"),
    ...way(81, "NetherNet (WebRTC) or RakNet, over UDP"),
    rect(40, 126, WIDTH - 80, 334, theme.card, `rx="10" stroke="${accent}" stroke-width="2"`),
    text(WIDTH / 2, 160, "Geyserite", { size: 23, weight: 700, anchor: "middle" }),
    ...part(178, "Reads and writes Bedrock packets", "bedrock-protocol-rs, rak-rs"),
    ...part(246, "Translates, and remembers the world", "geyserite-core: one translator per packet"),
    ...part(314, "Reads and writes Java packets", "geyserite-protocol-java"),
    ...part(382, "Configuration, console, extensions", "geyserite-standalone, geyserite-api"),
    ...way(466, "The protocol of Java Edition, over TCP"),
    ...box(511, 74, "Java server", "Paper and others, or a proxy in front of them")
  ])
}

export interface Port {
  readonly explained: number
  readonly areas: ReadonlyArray<{ readonly name: string; readonly files: number; readonly ported: number }>
}

const round = (value: number) => Math.round(value * 10) / 10
const count = new Intl.NumberFormat("en-US")

export const portMap = (theme: Theme, { areas, explained }: Port) => {
  const [accent] = theme.series
  const left = 140
  const columns = 43
  const step = 11.6
  const size = 9.6
  let y = 78
  const files = areas.reduce((sum, area) => sum + area.files, 0)
  const ported = areas.reduce((sum, area) => sum + area.ported, 0)
  const missing = files - ported
  const body = [
    text(0, 22, `${count.format(ported)} of ${count.format(files)} Java files have a counterpart in Rust`, { size: 21, weight: 600 }),
    text(0, 48, "One square is one file of Geyser", { size: 17, color: theme.muted })
  ]
  for (const area of areas) {
    body.push(text(0, y + 13, area.name, { size: 17 }))
    for (let i = 0; i < area.files; i++) {
      const isPorted = i < area.ported
      const [x, top] = [round(left + (i % columns) * step), round(y + Math.floor(i / columns) * step)]
      body.push(isPorted
        ? rect(x, top, size, size, accent, `rx="2"`)
        : rect(x + 0.75, top + 0.75, size - 1.5, size - 1.5, "none", `rx="2" stroke="${theme.muted}" stroke-width="1.5"`))
    }
    y += Math.max(1, Math.ceil(area.files / columns)) * step + 13
  }
  y += 6
  body.push(
    rect(left, y, 11, 11, accent, `rx="2"`),
    text(left + 20, y + 11, "in Rust", { size: 16, color: theme.muted }),
    rect(left + 100.75, y + 0.75, 9.5, 9.5, "none", `rx="2" stroke="${theme.muted}" stroke-width="1.5"`),
    text(left + 120, y + 11, explained === missing ? "no counterpart, for a known reason" : `no counterpart, ${explained} of ${missing} for a known reason`, { size: 16, color: theme.muted })
  )
  return picture(theme, WIDTH, y + 22, `${count.format(ported)} of ${count.format(files)} Java files of Geyser have a counterpart in Rust`, body)
}
