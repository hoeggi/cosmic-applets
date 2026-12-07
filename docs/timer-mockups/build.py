#!/usr/bin/env python3
"""Builds docs/timer-mockups/index.html: the design for a countdown timer applet: presets and a
list of running timers in the popup (layout A of the first round), a count-in-ring panel button.

Built from docs/mockup-kit, so all mockups share one look.
All values are invented. Usage: python3 build.py index.html
"""
import os, sys

OUT = sys.argv[1]
sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "mockup-kit"))
from kit import GLYPHS, glyph, i, ib, header, DIV, toggle, pick, field, press, seg, theme_icon, CSS as BASE_CSS

for n in ["media-playback-pause", "media-playback-stop", "audio-volume-high", "edit-undo",
          "window-close", "appointment-soon", "list-remove"]:
    GLYPHS[n] = theme_icon(n)

# No theme has a timer or stopwatch icon; placeholders like the kit's own glyphs.
GLYPHS.update({
    "timer": glyph('<path d="M6 0h4v1.4H6z"/><path d="M8 2.3a6.3 6.3 0 1 0 0 12.6A6.3 6.3 0 0 0 8 2.3zm0 1.5a4.8 4.8 0 1 1 0 9.6 4.8 4.8 0 0 1 0-9.6z" fill-rule="evenodd"/><path d="M8 4.8v3.8l2.6 1.6.6-1-2-1.2V4.8z"/><path d="M12.6 2.4l1 1-1 1-1-1z"/>'),
    "lap": glyph('<path d="M3 1h1.4v14H3z"/><path d="M5 2h8l-2 3 2 3H5z"/>'),
    "tomato": glyph('<path d="M8 4.2c3.6 0 6 2.2 6 5.2S11.4 15 8 15 2 12.4 2 9.4s2.4-5.2 6-5.2z"/><path d="M7.4 1h1.2v3H7.4zM5 2.8l3 1.6 3-1.6-.6 1.8L8 5.4 5.6 4.6z" fill-opacity=".9"/>'),
})


# ---------- extra widgets ----------
def screen(key, title, note, body, tag=None):
    t = f'<span class="tag">{tag}</span>' if tag else ""
    return f'<section id="{key}"><h2>{title}{t}</h2><div class="popup">{body}</div><p>{note}</p></section>'


def heading(text, sub, letter=None):
    l = f'<span class="opt">{letter}</span>' if letter else ""
    return f'<section class="wide sh"><h3>{l}{text}</h3><p>{sub}</p></section>'


def gh(text, right=""):
    return f'<div class="gh flex"><span>{text}</span>{right}</div>'


def ring(pct, size=24, kind=""):
    """Progress ring as in the Transmission applet: remaining time drains clockwise."""
    r = size / 2 - 2
    c = 2 * 3.14159 * r
    return (f'<svg class="ring {kind}" width="{size}" height="{size}" viewBox="0 0 {size} {size}">'
            f'<circle cx="{size/2}" cy="{size/2}" r="{r}" class="bg"/>'
            f'<circle cx="{size/2}" cy="{size/2}" r="{r}" class="fg" stroke-dasharray="{c*pct/100:.1f} {c:.1f}" '
            f'transform="rotate(-90 {size/2} {size/2})"/></svg>')


def count_ring(pct, n, size=22):
    """Panel ring with the number of running timers centred inside, like the Transmission applet."""
    return f'<span class="cring">{ring(pct, size)}<b>{n}</b></span>'


def chips(*labels, active=None):
    return '<div class="chips">' + "".join(
        f'<span class="chip{" on" if l == active else ""}">{l}</span>' for l in labels) + "</div>"


def timer_row(name, left, total, pct, state="run", sub=None):
    """One running timer: ring, name, end time, remaining, pause/resume and remove."""
    btn = "media-playback-start" if state == "pause" else "media-playback-pause"
    if state == "done":
        right = f'<span class="v due">{left}</span>' + press("+1 min") + press("Dismiss", acc=True)
        return (f'<div class="row tr done">{ring(100, 28, "done")}<div class="t"><div class="n">{name}</div>'
                f'<div class="c">{sub or total}</div></div><div class="r">{right}</div></div>')
    cls = " paused" if state == "pause" else ""
    if state == "alarm":
        return (f'<div class="row tr">{i("appointment-soon", "dim")}<div class="t"><div class="n">{name}</div>'
                f'<div class="c">{sub or total}</div></div><div class="r"><span class="v big2">{left}</span>'
                f'{ib("window-close")}</div></div>')
    return (f'<div class="row tr{cls}">{ring(pct, 28)}<div class="t"><div class="n">{name}</div>'
            f'<div class="c">{sub or total}</div></div><div class="r"><span class="v big2">{left}</span>'
            f'{ib(btn)}{ib("window-close")}</div></div>')


def press(label="Press", disabled=False, acc=False):
    return f'<span class="btn{" acc" if acc else ""}{" dis" if disabled else ""}">{label}</span>'


def preset_tile(name, t, icon=None):
    ic = i(icon, "dim") if icon else ""
    return f'<div class="ptile">{ic}<div class="pn">{name}</div><div class="pt">{t}</div></div>'


def footer_row(label, icon="go-next"):
    return f'{DIV}<div class="row ft"><div class="t"><div class="n">{label}</div></div>{i(icon, "dim")}</div>'


def entry(text, ph=False, hint=""):
    cls = "ph" if ph else ""
    h = f'<span class="end c">{hint}</span>' if hint else ""
    return f'<div class="pad"><div class="in">{i("timer", "dim")}<span class="{cls}">{text}</span>{h}</div></div>'


# ---------- A: presets + list ----------
A_PRESETS = '<div class="ptiles">' + "".join([
    preset_tile("Tea", "4 min"), preset_tile("Eggs", "7 min"), preset_tile("Pasta", "11 min"),
    preset_tile("Focus", "25 min"), preset_tile("Break", "5 min"), '<div class="ptile add">' + i("list-add") + "</div>",
]) + "</div>"

a_idle = (
    header("Timers", back=False, actions=("emblem-system",))
    + entry("Name or time, e.g. pizza 12m", ph=True)
    + gh("Quick start")
    + A_PRESETS
    + gh("Running")
    + '<div class="blank sm"><div class="c">No timers running</div></div>'
)

a_run = (
    header("Timers", status="2 running", back=False, actions=("emblem-system",))
    + entry("Name or time, e.g. pizza 12m", ph=True)
    + gh("Quick start")
    + A_PRESETS
    + gh("Running", '<span class="link">Stop all</span>')
    + timer_row("Pasta", "8:41", "11 min · ends 19:32", 79)
    + timer_row("Tea", "1:07", "4 min · ends 19:25", 28)
    + timer_row("Laundry", "38:00", "45 min · paused", 84, state="pause")
)

a_done = (
    header("Timers", status="1 finished", back=False, actions=("emblem-system",))
    + '<div class="doneband">' + i("appointment-soon", "w24") + '<div class="t"><div class="h">Tea is ready</div>'
    + '<div class="c">4 min · finished 19:25 · ringing</div></div></div>'
    + '<div class="pad"><div class="acts">' + press("+1 min") + press("+5 min") + press("Dismiss", acc=True) + "</div></div>"
    + DIV
    + gh("Running")
    + timer_row("Pasta", "6:12", "11 min · ends 19:32", 56)
)

# ---------- settings ----------
settings = (
    header("Applet settings")
    + DIV
    + gh("Presets", '<span class="link">Add</span>')
    + "".join(
        f'<div class="row pick">{i("drag", "dim")}<div class="t"><div class="n">{n}</div></div><div class="r"><span class="c">{t}</span>{ib("edit-delete")}</div></div>'
        for n, t in [("Tea", "4 min"), ("Eggs", "7 min"), ("Pasta", "11 min"), ("Focus", "25 min"), ("Break", "5 min")])
    + gh("When a timer finishes")
    + pick(True, "Notification", "with +1 min / Dismiss")
    + pick(True, "Sound", "Bell · repeats 1 min")
    + pick(False, "Keep ringing until dismissed", "")
    + gh("Panel")
    + '<div class="row"><div class="t"><div class="n">Hide when idle</div><div class="c">Panel button only while a timer runs</div></div>' + toggle(False) + "</div>"
    + gh("Timers")
    + '<div class="row"><div class="t"><div class="n">Keep timers across restarts</div><div class="c">Timers keep counting while logged out</div></div>' + toggle(True) + "</div>"
)

notif = (
    '<div class="notif">' + i("timer", "w24") + '<div class="t"><div class="h">Tea is ready</div><div class="c">4 min timer · 19:25</div>'
    + '<div class="acts start">' + press("+1 min") + press("Dismiss") + "</div></div></div>"
)

# ---------- panel ----------
def bar(content):
    return f'<div class="bar"><span class="clock">Mon Dec 7 19:24</span><span class="sp"></span>{content}<span class="tray"><i></i><i></i></span></div>'


def ap(inner, cls=""):
    return f'<span class="ap {cls}">{inner}</span>'


PANEL = '<section class="wide"><h2>Panel button</h2><div class="bars">' + "".join(
    f"<figure>{bar(c)}<figcaption>{t}</figcaption></figure>" for c, t in [
        (ap(i("timer")), "Idle: the timer icon only (or hidden, see Settings)"),
        (ap(ring(72, 18) + "<span>8:41</span>"),
         "One timer: the icon becomes a ring that empties as time runs out, time left next to it. Ticks per second under 10 min, per minute above"),
        (ap(count_ring(28, 2) + "<span>1:07</span>"),
         "Several timers: the number running (paused ones not counted) inside the ring, like the Transmission applet. Ring and time belong to the one that finishes next"),
    ]) + "</div></section>"


SCREENS = "".join([
    heading("Popup",
            "One screen. A type-in field and preset tiles on top, all running timers below, each with its own ring, pause and remove. Several timers at once; the finished one jumps to the top with snooze buttons."),
    screen("a1", "Idle", "Click a tile to start it straight away. The field takes \"5m\", \"1h30\", \"pizza 12m\". + adds a preset from the field's contents.", a_idle),
    screen("a2", "Running", "Sorted by time left. Paused timers stay in the list, faded. Stop all only shows with two or more.", a_run),
    screen("a3", "Finished", "A banner over the list while it rings. +1 / +5 min restarts it as a snooze; Dismiss removes it.", a_done),
    heading("Settings and notification", "Settings open from the gear or right-click on the panel button. The notification is COSMIC's own, with action buttons."),
    screen("s1", "Settings", "Presets, what happens when a timer ends, and the panel. Timers are stored as end times, so they survive a restart or a crashed panel.", settings),
    '<section id="s2"><h2>Notification</h2>' + notif + "<p>Sent once when a timer ends; the sound carries on until dismissed or its repeat time runs out.</p></section>",
])

CSS = BASE_CSS + """
main{grid-template-columns:repeat(3,360px)}
.bars{grid-template-columns:repeat(3,360px);row-gap:20px}
.wide.sh{margin-top:6px}.sh h3{font-size:17px;line-height:24px;margin:0;font-weight:600;display:flex;align-items:center;gap:10px}.sh p{font-size:13px;color:var(--mut);margin:2px 0 -10px;max-width:1100px}
.opt{display:inline-flex;width:26px;height:26px;border-radius:13px;background:var(--acc);color:var(--onacc);align-items:center;justify-content:center;font-size:14px}
.i.w24{width:24px;height:24px;-webkit-mask-size:24px;mask-size:24px}
.gh.flex{display:flex;align-items:center;justify-content:space-between;padding-right:16px}
.ring .bg{fill:none;stroke:var(--btn);stroke-width:2.5}.ring .fg{fill:none;stroke:currentColor;stroke-width:2.5;stroke-linecap:round}
.ring.huge .bg,.ring.huge .fg{stroke-width:7}.ring.huge .fg{stroke:var(--acc)}
.ring.done .fg{stroke:var(--acc)}.ring.huge.done .bg{stroke:var(--acc);opacity:.35}
.ring.huge.set .fg{stroke:var(--btn)}
.ring.paused{opacity:.6}
.ap .cnt{font-size:11px;font-weight:600;padding:0 6px;border-radius:8px;background:var(--btn)}
.ap.done{background:var(--acc);color:var(--onacc)}.ap.done .ring .bg{stroke:transparent}.ap.done .ring .fg{stroke:var(--onacc)}
.ap.dimmed{opacity:.5}
.ap span{font-variant-numeric:tabular-nums}
.tr{gap:10px}.tr .r{gap:2px}.tr .v.big2{font-size:16px;margin-right:6px}
.tr.paused .t,.tr.paused .v,.tr.paused .ring{opacity:.5}
.tr .ring{color:var(--acc);flex:none}
.tr.done{background:var(--pri)}.v.due{color:var(--acc);margin-right:4px}
.ptiles{display:grid;grid-template-columns:repeat(3,1fr);gap:6px;padding:2px 12px 8px}
.ptile{display:flex;flex-direction:column;align-items:center;justify-content:center;gap:1px;padding:8px 0;border-radius:8px;background:var(--comp);min-height:52px}
.ptile .pn{font-weight:600;font-size:13px}.ptile .pt{font-size:12px;color:var(--mut)}
.ptile.add{background:transparent;box-shadow:inset 0 0 0 1.5px var(--div)}
.blank.sm{padding:14px 24px 16px}
.chips{display:flex;flex-wrap:wrap;gap:6px;padding:4px 12px 10px}
.chip.on{background:var(--acc);color:var(--onacc)}
.doneband{display:flex;align-items:center;gap:12px;margin:4px 12px 0;padding:12px;border-radius:10px;background:var(--acc);color:var(--onacc)}
.doneband .c{color:inherit;opacity:.8}.doneband .t{flex:1}
.acts.center{justify-content:center}.acts.start{justify-content:flex-start;margin-top:8px}
.dial{position:relative;display:flex;justify-content:center;padding:10px 0 6px}
.dial .dt,.sw .ov{position:absolute;inset:0;display:flex;flex-direction:column;align-items:center;justify-content:center}
.dv2{font-size:38px;line-height:44px;font-weight:600;font-variant-numeric:tabular-nums}.dv2.sm{font-size:28px;line-height:34px}
.steps{display:flex;justify-content:center;gap:6px;padding:4px 12px 8px}
.seg3{display:grid;grid-template-columns:repeat(3,1fr);background:var(--btn);border-radius:16px;padding:2px;text-align:center;font-size:13px;font-weight:600}
.seg3 span{padding:5px 0;border-radius:14px}.seg3 .on{background:var(--acc);color:var(--onacc)}
.two2{display:grid;grid-template-columns:1fr 100px;gap:8px}
.sw{position:relative;display:flex;flex-direction:column;align-items:center;padding:14px 0 10px}
.lap{display:grid;grid-template-columns:60px 1fr 80px;align-items:center;padding:6px 16px;font-size:13px}.lap .tn{text-align:right;font-variant-numeric:tabular-nums}
.pill{font-size:10px;font-weight:600;padding:1px 7px;border-radius:9px;background:var(--acc);color:var(--onacc);margin-left:6px}
.pdots{display:inline-flex;gap:5px;margin-left:6px;vertical-align:middle}.pdots b{width:8px;height:8px;border-radius:50%;box-shadow:inset 0 0 0 1.5px var(--mut)}
.pdots b.on{background:var(--acc);box-shadow:none}.pdots b.cur{box-shadow:inset 0 0 0 1.5px var(--acc)}
.big-in{padding-top:6px}.big-in .in{height:40px;font-size:15px}.in.on{box-shadow:inset 0 0 0 2px var(--acc)}
.caret{width:1.5px;height:18px;background:var(--on);margin-left:-6px}
.sugg .row{min-height:40px}.row.sel{background:var(--hover);border-radius:8px;margin:0 8px;padding:5px 8px}.row b{font-weight:600}
.cring{position:relative;display:inline-flex;width:22px;height:22px}.cring b{position:absolute;inset:0;display:flex;align-items:center;justify-content:center;font-size:10px;font-weight:700}
.notif{display:flex;gap:12px;width:360px;padding:14px 16px;border-radius:12px;background:var(--bg);box-shadow:0 4px 16px rgba(0,0,0,.35)}.notif .t{flex:1}
"""

HTML = f"""<!doctype html>
<html lang="en" data-theme="dark"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<title>Timer applet mockups</title>
<script>document.documentElement.dataset.theme=new URLSearchParams(location.search).get('theme')||'dark'</script>
<style>{CSS}</style></head><body>
<h1>Timer applet mockups</h1>
<div class="lead">A countdown timer applet: presets and running timers in one popup, a count-in-ring panel button. Static sample renderings with invented data, using COSMIC theme colours. Add ?theme=light for the light theme.</div>
<main>{PANEL}{SCREENS}</main>
</body></html>
"""
open(OUT, "w").write(HTML)
print(len(HTML))
