// Renders Permafrost's art from code: `pnpm brand`.
//
// The logo comes from src/ui/logo, the same grid every Kryoto app draws it from, a
// whole number of pixels to the unit; the name is in Teletext, Kryoto's typeface.
// Same code in, same pixels out.
//
//   art/permafrost-wordmark.svg      the name
//   art/permafrost-banner.png        README banner
//   art/permafrost-icon.png          the app's icon, large
//   art/kryo-file.png                what a .kryo looks like
//   art/default-cover.png            cover art for a repack that brings none
//   src-tauri/icons/icon.ico         the app
//   crates/setup/setup.ico           the setup, before a game's icon replaces it
//   crates/setup/src/mark.rs         the logo's icon for the setup to draw
//   docs/logo.png                    the README mark

import sharp from 'sharp'
import { mkdirSync, writeFileSync } from 'node:fs'
import path from 'node:path'
import { fileURLToPath } from 'node:url'
import { icon, toPaths, word } from '../src/ui/logo/scenes.mjs'

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..')
const at = (...p) => path.join(root, ...p)
for (const dir of ['art', 'docs', 'src-tauri/icons']) mkdirSync(at(dir), { recursive: true })

const INK = '#f5f5f5'
const TILE = '#0b0b0b'
const ICON = icon()
const ICON_PATH = toPaths(ICON).ink
const WORD_PATH = toPaths(word()).ink

const svg = (w, h, body) => `<svg xmlns="http://www.w3.org/2000/svg" width="${w}" height="${h}" viewBox="0 0 ${w} ${h}" shape-rendering="crispEdges">${body}</svg>`
const art = (d, x, y, unit) => `<path transform="translate(${x} ${y}) scale(${unit})" d="${d}" fill="${INK}"/>`

/** Teletext's own pixels, 15 x 60 of its 1000 units, traced from the text at one pixel to a unit. */
async function lettering(text) {
  const [CW, CH] = [15, 60]
  const { data, info } = await sharp({ text: { text: `<span foreground="white">${text}</span>`, font: 'Teletext Bold 1000', fontfile: at('public/fonts/teletext-bold.woff2'), rgba: true } })
    .raw()
    .toBuffer({ resolveWithObject: true })
  const lit = (x, y) => data[(y * info.width + x) * info.channels + 3] > 127
  let top = 0
  while (![...Array(info.width).keys()].some((x) => lit(x, top))) top++
  let left = 0
  while (![...Array(info.height).keys()].some((y) => lit(left, y))) left++
  let d = ''
  let [w, h] = [0, 0]
  for (let j = 0; top + (j + 0.5) * CH < info.height; j++) {
    const on = (i) => left + (i + 0.5) * CW < info.width && lit(Math.floor(left + (i + 0.5) * CW), Math.floor(top + (j + 0.5) * CH))
    for (let i = 0; left + (i + 0.5) * CW < info.width; i++) {
      if (!on(i)) continue
      const from = i
      while (on(i)) i++
      d += `M${from} ${j * 4}h${i - from}v4h${from - i}z`
      w = Math.max(w, i)
      h = (j + 1) * 4
    }
  }
  return { d, w, h }
}

/** The icon on a tile with corners stepped by the logo's own unit. */
function iconSvg(size) {
  const unit = Math.max(1, Math.floor((size * (size <= 32 ? 0.94 : size <= 48 ? 0.88 : 0.6)) / 14))
  const steps = size <= 48 ? 1 : 3
  let tile = ''
  for (let i = 0; i < steps; i++) {
    const inset = (steps - i) * unit
    tile += `<path d="M${inset} ${i * unit}h${size - inset * 2}v${size - i * 2 * unit}h${inset * 2 - size}z" fill="${TILE}"/>`
  }
  tile += `<path d="M0 ${steps * unit}h${size}v${size - steps * 2 * unit}h${-size}z" fill="${TILE}"/>`
  const pad = Math.floor((size - 14 * unit) / 2)
  return svg(size, size, tile + art(ICON_PATH, pad, pad, unit))
}

const png = (markup) => sharp(Buffer.from(markup)).png({ compressionLevel: 9 }).toBuffer()

async function ico(file, make) {
  const sizes = [16, 24, 32, 48, 64, 128, 256]
  const images = await Promise.all(sizes.map((s) => png(make(s))))
  const head = Buffer.alloc(6 + sizes.length * 16)
  head.writeUInt16LE(1, 2)
  head.writeUInt16LE(sizes.length, 4)
  let offset = head.length
  sizes.forEach((s, i) => {
    const row = 6 + i * 16
    head.writeUInt8(s % 256, row)
    head.writeUInt8(s % 256, row + 1)
    head.writeUInt16LE(1, row + 4)
    head.writeUInt16LE(32, row + 6)
    head.writeUInt32LE(images[i].length, row + 8)
    head.writeUInt32LE(offset, row + 12)
    offset += images[i].length
  })
  writeFileSync(file, Buffer.concat([head, ...images]))
}

// The name.
const name = await lettering('PERMAFROST')
writeFileSync(at('art/permafrost-wordmark.svg'), svg(name.w, name.h, `<path d="${name.d}" fill="${INK}"/>`))

// Icons.
await ico(at('src-tauri/icons/icon.ico'), iconSvg)
await ico(at('crates/setup/setup.ico'), iconSvg)
writeFileSync(at('art/permafrost-icon.png'), await png(iconSvg(1024)))
writeFileSync(at('docs/logo.png'), await png(iconSvg(256)))

// The README banner: the name, and kryo.to under it.
{
  const W = 1600
  const H = 480
  const unit = 2
  const body = `<rect width="${W}" height="${H}" fill="${TILE}"/>
    ${art(name.d, (W - name.w * unit) / 2, 150, unit)}
    ${art(WORD_PATH, (W - 44 * 4) / 2, 316, 4)}`
  writeFileSync(at('art/permafrost-banner.png'), await png(svg(W, H, body)))
}

// A .kryo: a folded page with the icon on it.
{
  const S = 512
  const fold = 112
  const left = 84
  const right = S - 84
  const top = 32
  const bottom = S - 32
  const page = `M${left} ${top}H${right - fold}L${right} ${top + fold}V${bottom}H${left}Z`
  const body = `<path d="${page}" fill="${TILE}"/>
    <path d="${page}" fill="none" stroke="${INK}" stroke-width="10"/>
    <path d="M${right - fold} ${top}V${top + fold}H${right}" fill="none" stroke="${INK}" stroke-width="10"/>
    ${art(ICON_PATH, (S - 14 * 14) / 2, 214, 14)}`
  writeFileSync(at('art/kryo-file.png'), await png(svg(S, S, body)))
}

// The cover a repack gets when it brings none of its own: a plain game case.
{
  const W = 744
  const H = 1200
  const body = `<rect width="${W}" height="${H}" fill="${TILE}"/>
    <rect x="96" y="210" width="552" height="780" fill="none" stroke="${INK}" stroke-width="6"/>
    <rect x="114" y="228" width="516" height="744" fill="none" stroke="${INK}" stroke-opacity=".5" stroke-width="6"/>
    ${art(ICON_PATH, (W - 14 * 22) / 2, 600 - 7 * 22, 22)}`
  writeFileSync(at('art/default-cover.png'), await png(svg(W, H, body)))
}

// The setup draws the icon itself: runs of lit cells.
{
  const runs = []
  for (let y = 0; y < 14; y++) {
    for (let x = 0; x < 14; x++) {
      const from = x
      while (x < 14 && ICON.b[y * 14 + x]) x++
      if (x > from) runs.push(`(${from}, ${y}, ${x - from})`)
    }
  }
  const lines = []
  for (let i = 0; i < runs.length; i += 8) lines.push(`    ${runs.slice(i, i + 8).join(', ')},`)
  writeFileSync(
    at('crates/setup/src/mark.rs'),
    `//! kryo.to's icon, written by \`scripts/brand.mjs\` from \`src/ui/logo\`. Do not edit.

/// Units to a side.
pub const MARK_SIZE: i32 = 14;

/// Runs of lit units: x, y, width.
#[rustfmt::skip]
pub const MARK: &[(i32, i32, i32)] = &[
${lines.join('\n')}
];
`,
  )
}

console.log('art rendered')
