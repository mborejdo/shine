// A profile card: `shine examples/card/card.typ` (light), `--input theme=dark` (dark corners).
// #halo and #glow are in scope: what they wrap shines on HDR displays.

#let dark = sys.inputs.at("theme", default: "light") == "dark"
#let corner = if dark { rgb("#0d1117") } else { white }
#let ink = rgb("#1f2328")
#let accent = rgb("#0969da")
#let muted = rgb("#59636e")

#set page(width: 1600pt, height: 480pt, margin: 0pt, fill: corner)
#set text(font: "Inter", fill: ink)

#box(width: 100%, height: 100%, radius: 36pt, clip: true, fill: white)[
  // A dot grid that fades out towards the text.
  #place(rect(
    width: 100%,
    height: 100%,
    fill: tiling(size: (24pt, 24pt), place(dx: 11pt, dy: 11pt, circle(radius: 1.6pt, fill: rgb("#d0d7de")))),
  ))
  #place(rect(width: 100%, height: 100%, fill: gradient.linear(white.transparentize(100%), white, angle: 0deg)))

  // The subject: a photo cutout goes here (#image("photo.png", width: 440pt)); a silhouette
  // stands in.
  #place(dx: 60pt, dy: 60pt, halo(40)[
    #box(width: 380pt, height: 420pt)[
      #place(dx: 110pt, circle(radius: 80pt, fill: rgb("#8c959f")))
      #place(dy: 190pt, rect(width: 380pt, height: 260pt, radius: (top: 190pt), fill: rgb("#57606a")))
    ]
  ])

  #place(dx: 560pt, dy: 0pt, box(height: 480pt, align(horizon, stack(
    dir: ttb,
    spacing: 28pt,
    text(size: 104pt, weight: "bold", tracking: -2pt)[Ada Example],
    glow(0.8)[#text(size: 46pt, weight: "bold", fill: accent)[Software architect & fullstack engineer]],
    text(font: "Fira Code", size: 30pt, fill: muted)[TypeScript | Rust | AI agents | Berlin],
  ))))
]
