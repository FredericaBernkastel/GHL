"""The kit's controls: the pieces a person sets a value with, in the kit's measures and light.

ui/tools/kit.py takes from here the controls' CSS, their specimens on the kit's page and their rows in the kit's section
of ui/spec.html; ui/tools/mock_settings.py draws the settings window with them.

The kit had no controls for regular input until the settings window was drawn. They are cut from the field
(23 high, a fill at 15 %, one corner cut) and keep its three rules: what is on, or chosen, is a warm fill; the
keyboard's focus is the focus colour's hairline and nothing else is in that colour; a thing found by a search is
teal, the cool accent the look gives small marks. The program has them as a crate of its own, ui/controls, started from
egui_component (MIT, the egui 0.37 release 0.4.0) and carried to the set shadcn/ui has; MAP below says, for each of
shadcn/ui's components, where it starts and what it is here.
"""
import html
import math
import re

import wires

# ---- the controls' rules, written into kit.css and into the specification's copy of it ------------------------------
CSS = r'''
/* ---- controls: what a person sets a value with, in the language of the console's own instruments: the breakers and the buses of the dial's
   circuit, its scale and its needle, the cells of the honeycomb, the marked corners of a readout. A field is 23 high, a fill at 15 % on a hairline whose
   first stretch is bright, one corner cut. On, or chosen, is warm; the keyboard's focus is its hairline (.k-focus) and nothing else wears that colour; what a
   search found is teal (.k-hl), the cool accent the look gives small marks. A value changed from the one the program
   ships has a warm mark (.k-mod) and its shipped value beside it (.k-reset) ------------------------------------------------ */
.k-input{position:relative;display:flex;align-items:center;gap:8px;box-sizing:border-box;min-width:0;height:var(--k-field);padding:0 10px;--ctr:6px;--f:color-mix(in srgb,var(--k-chrome) var(--k-s3),transparent);--n:16px;
  background:linear-gradient(var(--k-chrome2),var(--k-chrome2)) 0 100%/var(--n) 1px no-repeat,linear-gradient(color-mix(in srgb,var(--k-chrome2) 40%,transparent) 0 0) 0 100%/100% 1px no-repeat,var(--f);clip-path:polygon(0 0,calc(100% - var(--ctr)) 0,100% var(--ctr),100% 100%,0 100%);
  font:500 var(--k-t-body)/1 var(--c-font);color:var(--c-ink)}
.k-input>.k-icon{width:14px;height:14px;flex:none;color:var(--c-ink3)}
.k-input>span{flex:1;min-width:0;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
.k-input>span:empty::before{content:attr(data-hint);color:var(--c-ink3)}
.k-input>small{flex:none;font:600 var(--k-t-cap)/1 var(--c-font);color:var(--c-ink3);white-space:nowrap}
.k-input>.k-key{flex:none;font-size:var(--k-t-cap)}
.k-input.is-caret>span::after{content:"";display:inline-block;width:1px;height:1.15em;margin-left:1px;vertical-align:-.2em;background:var(--c-accent)}
.k-input.k-large{height:32px;padding:0 12px;--ctr:8px;font-size:var(--k-t-label)} .k-input.k-large>.k-icon{width:16px;height:16px}
.k-input.is-mono>span{font:400 11.5px/1 var(--c-mono);color:var(--c-holo2)}
.k-input.is-wrong{box-shadow:inset 3px 0 0 var(--c-warn)}
.k-input.is-off{--f:color-mix(in srgb,var(--k-chrome) var(--k-s1),transparent);--n:0px;color:var(--c-ink3)}
/* a small square button inside a field: clear it, step through what it found */
.k-input>i:not(.k-key){display:grid;place-items:center;flex:none;width:18px;height:18px;margin-right:-4px;color:var(--c-ink2);background:color-mix(in srgb,var(--k-chrome) var(--k-s2),transparent)}
.k-input>i:not(.k-key)>.k-icon{width:12px;height:12px}
.k-input>i.is-up::before,.k-input>i.is-down::before{content:"";border:4px solid transparent}
.k-input>i.is-up::before{border-bottom-color:currentColor;translate:0 -2px} .k-input>i.is-down::before{border-top-color:currentColor;translate:0 2px}

/* a switch is a breaker through two holes of the page: the page is its board. The blade lies on it, solid, and goes down at each hole; from there its
   wires run under the page, dashed, as a draughtsman draws what is hidden, and fainter with every dash until they are out of sight. On, it is closed and
   carries: warm; off, the blade is lifted out of its second hole. Hairlines of a pixel, no shadow and nothing blurred */
__SWITCH_CSS__
/* a check is a lamp of the console's honeycomb: a cell of it, 14 across; on, its core is warm and lit; some of a group on, half a core */
.k-check{position:relative;display:inline-block;flex:none;width:14px;height:16px;vertical-align:middle}
.k-check::before{content:"";position:absolute;inset:0;background:color-mix(in srgb,var(--k-chrome2) 90%,transparent);-webkit-mask:__HEXRING__ 0 0/100% 100% no-repeat;mask:__HEXRING__ 0 0/100% 100% no-repeat}
.k-check::after{content:"";position:absolute;inset:3px;background:color-mix(in srgb,var(--k-chrome) var(--k-s3),transparent);clip-path:polygon(50% 0,100% 25%,100% 75%,50% 100%,0 75%,0 25%)}
.k-check.is-on::before,.k-check.is-some::before{background:var(--c-hot)} .k-check.is-on::after{background:var(--c-hot)} .k-check.is-some::after{background:linear-gradient(var(--c-hot),var(--c-hot)) 0 50%/100% 3px no-repeat}
.k-check.is-on{filter:drop-shadow(0 0 3px color-mix(in srgb,var(--c-hot) 60%,transparent))}
/* a slider is the dial's scale unrolled: a hairline with its ticks, longer every fifth; under it the band up to the value, in marks as the
   dial's inner ring is; the value a needle across both; over the scale a small mark where the program ships it (--s) */
.k-slider{position:relative;display:block;flex:1;min-width:120px;height:20px;--v:50%;--t:color-mix(in srgb,var(--k-chrome2) 55%,transparent);--b:var(--c-holo2)}
.k-slider::before{content:"";position:absolute;left:0;right:0;top:1px;height:16px;background:linear-gradient(var(--t),var(--t)) 0 8px/100% 1px no-repeat,
  repeating-linear-gradient(90deg,var(--t) 0 1px,transparent 1px 6px) 0 5px/100% 3px no-repeat,repeating-linear-gradient(90deg,var(--t) 0 1px,transparent 1px 30px) 0 1px/100% 7px no-repeat,
  repeating-linear-gradient(90deg,color-mix(in srgb,var(--k-chrome) var(--k-s4),transparent) 0 4px,transparent 4px 6px) 0 11px/100% 4px no-repeat}
.k-slider>i{content:"";position:absolute;left:0;top:12px;height:4px;width:var(--v);background:repeating-linear-gradient(90deg,var(--b) 0 4px,transparent 4px 6px)}
.k-slider>b{position:absolute;left:var(--v);top:0;width:2px;height:20px;translate:-1px 0;background:var(--n,var(--c-glow));filter:drop-shadow(0 0 3px color-mix(in srgb,var(--n,var(--c-glow)) 80%,transparent))}
.k-slider>u{position:absolute;left:var(--s);top:-5px;width:7px;height:5px;translate:-3.5px 0;background:var(--c-ink3);clip-path:polygon(0 0,100% 0,50% 100%)}
.k-slider.is-mod{--n:var(--c-hot);--b:color-mix(in srgb,var(--c-hot) 75%,transparent)}
.k-slider.is-off{opacity:.4}
/* the frames a second of a run (rate()): a scale of equal ratios in the slider's ticks, each as high as the speed left at its rate; the
   value a post, the shipped one marked; under it the common rates, and how much slower the run is at each */
.k-rate{display:block;flex:none;overflow:visible}
.k-rate>path{fill:color-mix(in srgb,var(--k-chrome2) 45%,transparent)} .k-rate>path.is-on{fill:var(--c-holo2)} .k-rate>path.is-named{fill:var(--k-chrome2)}
.k-rate>path.is-own{fill:var(--c-ink3)} .k-rate>path.is-post{fill:var(--c-glow)}
.k-rate>text{dominant-baseline:central;font:600 var(--k-t-cap)/1 var(--c-font);fill:var(--c-ink3)} .k-rate>text.is-mid,.k-rate>text>.is-mid{text-anchor:middle}
.k-rate>.is-body{font:500 var(--k-t-body)/1 var(--c-font);fill:var(--c-ink2)} .k-rate>.is-num,.k-rate>text>.is-num{font:400 var(--k-t-body)/1 var(--c-num)}
.k-rate>text>.is-beside{fill:var(--c-ink3)}
.k-rate>.is-now{fill:var(--c-ink)} .k-rate.is-mod>.is-now,.k-rate.is-mod>path.is-post{fill:var(--c-hot)}
.k-rate:is(:hover,.is-over)>path.is-post{fill:#fff}
/* a figure is a small readout: its four corners marked, the number in its own face, its unit, and two chevrons that step it */
.k-number{position:relative;display:inline-flex;align-items:stretch;flex:none;height:var(--k-field);--d:var(--k-chrome2);
  background:linear-gradient(var(--d),var(--d)) 0 0/2px 2px no-repeat,linear-gradient(var(--d),var(--d)) 100% 0/2px 2px no-repeat,linear-gradient(var(--d),var(--d)) 0 100%/2px 2px no-repeat,linear-gradient(var(--d),var(--d)) 100% 100%/2px 2px no-repeat,
    color-mix(in srgb,var(--k-chrome) var(--k-s2),transparent);font:600 var(--k-t-body)/1 var(--c-font);color:var(--c-ink)}
.k-number>b{display:flex;align-items:center;justify-content:flex-end;min-width:4ch;padding:0 4px 0 10px;font-family:var(--c-num);font-weight:400;font-size:14px}
.k-number>small{display:flex;align-items:center;padding:0 9px 0 0;font:500 var(--k-t-body)/1 var(--c-font);color:var(--c-ink3)}
.k-number>i{position:relative;width:16px;border-left:1px solid color-mix(in srgb,var(--k-chrome2) 30%,transparent)}
.k-number>i::before,.k-number>i::after{content:"";position:absolute;left:5px;width:4px;height:4px;border:solid var(--c-ink3);border-width:1px 0 0 1px;rotate:45deg} .k-number>i::before{top:7px} .k-number>i::after{bottom:6px;rotate:225deg}
.k-number.is-mod>b{color:var(--c-hot)} .k-number.is-mod{--d:var(--c-hot)}
/* a choice of one among many: closed, a field with how many there are and a chevron in a cell of its own; open, the list under it */
.k-select{display:inline-flex;align-items:center;justify-content:space-between;gap:10px;box-sizing:border-box;min-width:150px;height:var(--k-field);padding:0 7px 0 10px;--ctr:6px;
  background:linear-gradient(color-mix(in srgb,var(--k-chrome2) 30%,transparent) 0 0) calc(100% - 25px) 5px/1px 13px no-repeat,color-mix(in srgb,var(--k-chrome) var(--k-s3),transparent);clip-path:polygon(0 0,calc(100% - var(--ctr)) 0,100% var(--ctr),100% 100%,0 100%);
  font:500 var(--k-t-body)/1 var(--c-font);color:var(--c-ink);white-space:nowrap}
.k-select>span:first-child{flex:1} .k-select>small{margin-right:10px;font:400 10px/1 var(--c-num);color:var(--c-ink3)}
.k-select>.k-icon{width:12px;height:12px;color:var(--c-ink3)}
.k-select.is-mod>span:first-child{color:var(--c-hot)}
/* the plate of what comes up over the rest (a list, a tip, a question, the message row): the ground with the chrome at 15 %, opaque, a hairline round it */
:is(.k-list,.k-tip,.k-ask,.k-toast,.k-colours){--k-pop:linear-gradient(color-mix(in srgb,var(--k-chrome) var(--k-s3),transparent) 0 0),var(--c-bg)}
/* a list that comes up: a select's, a menu's, a combobox's matches. It hangs on a bus: a pale line on top with the ruler's ticks, and down its
   left a wire that every row is tapped from (--tail: from the last tap to the plate's foot). The row the keys or the pointer are on is bracketed and
   its tap lit; the one chosen, or a switch that is on, has its contact closed, warm; a row that cannot be taken now hangs by a dashed wire, as an
   engine the rule leaves out does */
.k-list{position:relative;display:grid;min-width:180px;padding:9px 0 9px;--w:color-mix(in srgb,var(--k-chrome2) 65%,transparent);--h:color-mix(in srgb,var(--k-chrome2) 38%,transparent);--cut:9px;--tail:21px;
  isolation:isolate;filter:drop-shadow(0 10px 22px #000)}
.k-list::before{content:"";position:absolute;inset:0;z-index:-1;clip-path:polygon(0 0,100% 0,100% calc(100% - var(--cut)),calc(100% - var(--cut)) 100%,0 100%);
  background:linear-gradient(var(--c-glow),var(--c-glow)) 0 0/100% 1px no-repeat,linear-gradient(var(--w),var(--w)) 11px 0/1px calc(100% - var(--tail)) no-repeat,repeating-linear-gradient(90deg,var(--w) 0 1px,transparent 1px 8px) 11px 1px/calc(100% - 12px) 3px no-repeat,
    linear-gradient(-45deg,transparent calc(.7071*var(--cut)),var(--h) 0 calc(.7071*var(--cut) + 1px),transparent 0),linear-gradient(var(--h),var(--h)) 0 0/1px 100% no-repeat,linear-gradient(var(--h),var(--h)) 100% 0/1px 100% no-repeat,linear-gradient(var(--h),var(--h)) 0 100%/100% 1px no-repeat,var(--k-pop)}
.k-list>div{position:relative;display:grid;grid-template-columns:31px minmax(0,1fr) auto;gap:8px;align-items:center;height:24px;padding:0 14px 0 0;font:500 var(--k-t-body)/1 var(--c-font);color:var(--c-ink);white-space:nowrap}
/* the tap: from the wire to the row, with a junction on the wire; a contact in it where the row can be on */
.k-list>div::before{content:"";height:14px;background:var(--w);-webkit-mask:__TAP__ 0 50%/31px 14px no-repeat;mask:__TAP__ 0 50%/31px 14px no-repeat}
.k-list>div.is-switch::before{-webkit-mask-image:__OPEN__;mask-image:__OPEN__} .k-list>div:is(.is-chosen,.is-closed)::before{background:var(--c-hot);-webkit-mask-image:__CLOSED__;mask-image:__CLOSED__}
.k-list>div.is-off{color:var(--c-ink3)} .k-list>div.is-off::before{-webkit-mask-image:__DASHED__;mask-image:__DASHED__}
.k-list>div:is(.is-on,:hover,.is-over):not(.is-off,.is-chosen,.is-closed)::before{background:var(--c-glow)}
/* the row in hand: brackets at its ends, its light falling off to the right */
.k-list>div.is-on::after,.k-list>div:is(:hover,.is-over):not(.is-off)::after{content:"";position:absolute;inset:1px 5px 1px 31px;pointer-events:none;--e:var(--c-glow);
  background:linear-gradient(var(--e),var(--e)) 0 0/4px 1px no-repeat,linear-gradient(var(--e),var(--e)) 0 0/1px 100% no-repeat,linear-gradient(var(--e),var(--e)) 0 100%/4px 1px no-repeat,
    linear-gradient(var(--e),var(--e)) 100% 0/4px 1px no-repeat,linear-gradient(var(--e),var(--e)) 100% 0/1px 100% no-repeat,linear-gradient(var(--e),var(--e)) 100% 100%/4px 1px no-repeat,
    linear-gradient(90deg,color-mix(in srgb,var(--k-chrome) 45%,transparent),color-mix(in srgb,var(--k-chrome) 12%,transparent))}
.k-list>div>*{position:relative;z-index:1}
.k-list>div>small{font:600 var(--k-t-cap)/1 var(--c-font);color:var(--c-ink3)}
.k-list>p{margin:6px 12px 3px 39px;font:600 var(--k-t-cap)/1 var(--c-font);letter-spacing:.06em;text-transform:uppercase;color:var(--c-ink3)}
.k-list>hr{height:1px;margin:4px 0 4px 11px;border:0;background:color-mix(in srgb,var(--k-chrome2) 35%,transparent)}
/* a few choices side by side, their ends aslant as a row of keys of the console: the chosen one warm */
.k-seg{display:inline-flex;flex:none;gap:0;--sl:7px}
.k-seg>span{display:inline-flex;align-items:center;gap:6px;height:var(--k-field);margin-left:calc(3px - var(--sl));padding:0 calc(8px + var(--sl));background:color-mix(in srgb,var(--k-chrome) 18%,transparent);
  clip-path:polygon(var(--sl) 0,100% 0,calc(100% - var(--sl)) 100%,0 100%);font:500 var(--k-t-body)/1 var(--c-font);color:var(--c-ink2);white-space:nowrap}
.k-seg>span:first-child{margin-left:0;padding-left:11px;clip-path:polygon(0 0,100% 0,calc(100% - var(--sl)) 100%,0 100%)}
.k-seg>span:last-child{padding-right:12px;clip-path:polygon(var(--sl) 0,calc(100% - 6px) 0,100% 6px,100% 100%,0 100%)}
.k-seg>span.is-on{background:var(--c-hot);color:var(--c-bg);font-weight:600}
.k-seg>span>.k-icon{width:14px;height:14px}
/* buttons: a plate at 30 % with two opposite corners cut and its edge marked at every corner (--e), as a target is: faint at rest, pale and
   longer under the pointer. The one action a place asks for is warm (.is-main); quiet, outlined, a warning */
.k-btn{display:inline-flex;align-items:center;justify-content:center;gap:7px;flex:none;box-sizing:border-box;height:28px;padding:0 16px;--ctr:7px;--e:color-mix(in srgb,var(--k-chrome2) 75%,transparent);--m:7px;--f:color-mix(in srgb,var(--k-chrome) var(--k-s4),transparent);white-space:nowrap;
  background:linear-gradient(225deg,transparent calc(.7071*var(--ctr)),var(--e) 0 calc(.7071*var(--ctr) + 1px),transparent 0),linear-gradient(45deg,transparent calc(.7071*var(--ctr)),var(--e) 0 calc(.7071*var(--ctr) + 1px),transparent 0),
    linear-gradient(var(--e),var(--e)) 0 0/var(--m) 1px no-repeat,linear-gradient(var(--e),var(--e)) 0 0/1px var(--m) no-repeat,linear-gradient(var(--e),var(--e)) 100% 100%/var(--m) 1px no-repeat,linear-gradient(var(--e),var(--e)) 100% 100%/1px var(--m) no-repeat,var(--f);
  clip-path:polygon(0 0,calc(100% - var(--ctr)) 0,100% var(--ctr),100% 100%,var(--ctr) 100%,0 calc(100% - var(--ctr)));transition:--m var(--k-step);
  font:600 var(--k-t-body)/1 var(--c-font);color:var(--c-ink)}
.k-btn>.k-icon{width:14px;height:14px}
.k-btn.is-main{--f:var(--c-hot);--e:transparent;color:var(--c-bg)}
.k-btn.is-quiet{--f:transparent;--e:transparent;color:var(--c-ink2)}
.k-btn.is-line{--f:transparent;--m:200px}
.k-btn.is-warn{--f:color-mix(in srgb,var(--c-warn) 20%,transparent);--e:var(--c-warn);color:var(--c-warn)}
.k-btn.is-off{opacity:.4}
.k-btn.k-small{height:var(--k-field);padding:0 11px;--ctr:6px;--m:5px;font-size:var(--k-t-cap)}
/* a small word on a fill, its ends aslant: a count, a kind, a state */
.k-badge{display:inline-flex;align-items:center;gap:4px;flex:none;height:16px;padding:0 9px;font:600 var(--k-t-cap)/1 var(--c-font);letter-spacing:.03em;white-space:nowrap;clip-path:polygon(5px 0,100% 0,calc(100% - 5px) 100%,0 100%);
  color:var(--c-ink2);background:color-mix(in srgb,var(--k-chrome) 24%,transparent)}
.k-badge.is-hot{color:var(--c-hot);background:color-mix(in srgb,var(--c-hot) 22%,transparent)}
.k-badge.is-cool{color:var(--c-cool2);background:color-mix(in srgb,var(--c-cool) 20%,transparent)}
.k-badge.is-warn{color:var(--c-warn);background:color-mix(in srgb,var(--c-warn) 20%,transparent)}
/* changed from what the program ships: a warm diamond; the shipped value and the way back to it */
.k-mod{display:inline-block;flex:none;width:7px;height:7px;background:var(--c-hot);clip-path:polygon(50% 0,100% 50%,50% 100%,0 50%)}
.k-reset{display:inline-flex;align-items:center;justify-content:flex-end;gap:8px;flex:none;max-width:100%;font:500 var(--k-t-cap)/1.25 var(--c-font);color:var(--c-ink3);text-align:right}
.k-reset>.k-btn{flex:none}
.k-reset>b{font-weight:600;color:var(--c-ink2)}
.k-reset>.k-btn{height:20px;padding:0 8px;font-size:var(--k-t-cap)}
/* the states of the rule, a cell of a honeycomb each, in its own colour with its number: on, the cell is full; off, its outline alone. (.k-comb: rows of
   sixteen, every other one half a cell in) */
.k-comb{position:relative;display:block;flex:none} .k-comb>.k-chip{position:absolute}
.k-chip{position:relative;display:inline-grid;place-items:center;flex:none;box-sizing:border-box;width:30px;height:34px;font:400 11px/1 var(--c-num);color:var(--c-ink3)}
.k-chip::before{content:"";position:absolute;inset:0;background:color-mix(in srgb,var(--st,#000) 55%,var(--k-chrome2));opacity:.55;-webkit-mask:__HEXRING30__ 0 0/100% 100% no-repeat;mask:__HEXRING30__ 0 0/100% 100% no-repeat}
.k-chip>i{display:none} .k-chip>*{position:relative}
/* of states to choose from: the one in hand between the corners of a target, one whose colour is a person's own with the mark of what is changed */
.k-chip.is-changed>b::after{content:"";position:absolute;right:-9px;top:-9px;width:6px;height:6px;rotate:45deg;background:var(--c-hot);box-shadow:0 0 0 1px var(--c-bg)}
.k-chip.is-hand{z-index:2} .k-comb.is-keyed{--hand:var(--c-accent)} .k-chip.is-hand>b::before{content:"";position:absolute;left:50%;top:50%;width:35px;height:37px;translate:-50% -50%;--e:var(--hand,var(--c-glow));background:linear-gradient(var(--e),var(--e)) 0 0/7px 1px no-repeat,linear-gradient(var(--e),var(--e)) 0 0/1px 7px no-repeat,linear-gradient(var(--e),var(--e)) 0 100%/7px 1px no-repeat,linear-gradient(var(--e),var(--e)) 0 100%/1px 7px no-repeat,linear-gradient(var(--e),var(--e)) 100% 0/7px 1px no-repeat,linear-gradient(var(--e),var(--e)) 100% 0/1px 7px no-repeat,linear-gradient(var(--e),var(--e)) 100% 100%/7px 1px no-repeat,linear-gradient(var(--e),var(--e)) 100% 100%/1px 7px no-repeat}
.k-chip.is-on{color:var(--ink,#fff)} .k-chip.is-on::before{opacity:1;background:color-mix(in srgb,var(--st,#000) 80%,#fff)}
.k-chip.is-on::after{content:"";position:absolute;inset:3px;z-index:0;background:var(--st,#000);clip-path:polygon(50% 0,100% 25%,100% 75%,50% 100%,0 75%,0 25%)} .k-chip>b{z-index:1;font-weight:400}
.k-chip.is-off{opacity:.35}
/* where a page is: its groups from the top, the last one where it stands */
.k-crumbs{display:flex;align-items:center;gap:5px;flex-wrap:wrap;font:500 var(--k-t-body)/1 var(--c-font);color:var(--c-ink3)}
.k-crumbs>.k-icon{width:10px;height:10px;color:var(--k-chrome2)}
.k-crumbs>span:last-child{color:var(--c-ink)}
/* a group's head within a page: it folds; a hairline runs from it to the edge */
.k-fold{display:flex;align-items:center;gap:8px;height:30px;font:600 var(--k-t-label)/1 var(--c-font);color:var(--c-glow);white-space:nowrap}
.k-fold>.k-icon{width:12px;height:12px;color:var(--c-ink3)}
.k-fold>small{font:600 var(--k-t-cap)/1 var(--c-font);color:var(--c-ink3)}
.k-fold::after{content:"";flex:1;height:7px;--l:color-mix(in srgb,var(--k-chrome2) 42%,transparent);background:linear-gradient(var(--l),var(--l)) 0 3px/100% 1px no-repeat,linear-gradient(var(--l),var(--l)) 100% 0/1px 7px no-repeat}
/* a setting: its name and what it changes at the left, its control, then its shipped value where it is changed */
.k-set{position:relative;display:grid;grid-template-columns:minmax(0,1fr) minmax(0,var(--ctl-w,340px)) var(--back-w,150px);gap:4px 22px;align-items:center;padding:9px 12px 9px 16px}
.k-set+.k-set{box-shadow:inset 0 1px 0 color-mix(in srgb,var(--k-chrome2) 16%,transparent)}
.k-set>div{min-width:0}
/* (by type, not by place: a callout may stand first in the row) the name: an icon of 16 in its own column, or room for one */
.k-set>div:nth-of-type(1){display:grid;grid-template-columns:16px minmax(0,1fr);column-gap:8px;align-items:baseline}
.k-set>div:nth-of-type(1)>.k-icon{grid-column:1;grid-row:1/span 2;align-self:start;width:16px;height:16px;margin-top:-1px;color:var(--c-holo2)}
.k-set>div:nth-of-type(1)>b{grid-column:2;font:600 var(--k-t-label)/1.15 var(--c-font);color:var(--c-ink)}
.k-set>div:nth-of-type(1)>span{grid-column:2;margin-top:3px;font:500 var(--k-t-body)/1.3 var(--c-font);color:var(--c-ink3)}
.k-set>div:nth-of-type(2){display:flex;align-items:center;gap:10px}
.k-set>div:nth-of-type(3){justify-self:end}
.k-set.is-mod::before{content:"";position:absolute;left:0;top:9px;bottom:9px;width:2px;background:var(--c-hot)}
.k-set.is-hit{background:color-mix(in srgb,var(--c-cool) 7%,transparent)}
.k-set.is-hit::after{content:"";position:absolute;right:0;top:9px;bottom:9px;width:2px;background:var(--c-cool)}
.k-set.is-dim,.k-set .k-body.is-off{opacity:.4}
.k-set.is-wide{grid-template-columns:minmax(0,1fr) var(--back-w,150px)} .k-set.is-wide>div:nth-of-type(2){grid-column:1/-1;grid-row:2} .k-set.is-wide>div:nth-of-type(3){grid-column:2;grid-row:1}
/* what a search found, in a name: teal, on a teal ground */
.k-hl{color:var(--c-cool2);background:color-mix(in srgb,var(--c-cool) 18%,transparent);box-shadow:inset 0 -1px 0 var(--c-cool)}
/* a line of words about the place: what the display is, why a thing cannot be set here */
.k-note{position:relative;display:flex;align-items:center;gap:10px;padding:8px 12px 8px calc(var(--k-bar) + 10px);font:500 var(--k-t-body)/1.3 var(--c-font);color:var(--c-ink2);
  background:color-mix(in srgb,var(--k-chrome) var(--k-s1),transparent)}
.k-note::before{content:"";position:absolute;left:0;top:0;bottom:0;width:var(--k-bar);background:var(--bar,var(--k-chrome2))}
.k-note>.k-icon{width:16px;height:16px;flex:none;color:var(--c-holo2)}
.k-note>b{font-weight:600;color:var(--c-ink)}
.k-note.is-warn{--bar:var(--c-warn)}
/* nothing found: what was looked for, and the way out */
.k-empty{display:grid;justify-items:center;gap:8px;padding:28px 16px;text-align:center}
.k-empty>.k-icon{width:40px;height:40px;color:var(--k-chrome2)}
.k-empty>b{font:600 var(--k-t-label)/1.2 var(--c-font);color:var(--c-ink)}
.k-empty>span{font:500 var(--k-t-body)/1.3 var(--c-font);color:var(--c-ink3)}
/* and what is on its way, where it will stand: the same with a spinner; in a line of words a small one before them */
.k-empty.is-work>.k-spin{justify-self:center} .k-doing{display:flex;align-items:center;gap:6px;font:500 var(--k-t-body)/1.2 var(--c-font);color:var(--c-ink3)}
/* pages of one place: the one shown has a warm line under its name */
.k-tabs{display:flex;gap:20px;box-shadow:inset 0 -1px 0 color-mix(in srgb,var(--k-chrome2) 30%,transparent)}
.k-tabs>span{display:inline-flex;align-items:center;gap:6px;height:30px;font:600 var(--k-t-label)/1 var(--c-font);color:var(--c-ink3);white-space:nowrap}
.k-tabs>span.is-on{color:var(--c-ink);box-shadow:inset 0 -2px 0 var(--c-hot)}
.k-tabs>span>.k-badge{height:14px}
/* where a long thing scrolls: a pale thumb at its right edge, its top and height given */
.k-scroll{position:absolute;right:2px;width:3px;background:color-mix(in srgb,var(--k-chrome2) 55%,transparent);pointer-events:none}
/* the tree, as the settings window has it: a group's count of what a search found, its mark of what is changed */
/* a tree hangs on wires as a list does: one down from the group that is open, a tap to each of its own; what has nothing in it ends in a point (--wires,
   from `tree` in ui/tools/controls.py). The one chosen is bracketed, a warm bar before it */
.k-tree>div::after{content:"";position:absolute;inset:0;pointer-events:none;background:var(--wires,none)}
.k-tree>div.is-on{--e:color-mix(in srgb,var(--c-glow) 80%,transparent);--f0:45%;--f1:14%;background:linear-gradient(var(--e),var(--e)) 100% 0/4px 1px no-repeat,linear-gradient(var(--e),var(--e)) 100% 0/1px 100% no-repeat,linear-gradient(var(--e),var(--e)) 100% 100%/4px 1px no-repeat,
  linear-gradient(90deg,color-mix(in srgb,var(--k-chrome) var(--f0),transparent),color-mix(in srgb,var(--k-chrome) var(--f1),transparent))}
.k-tree>div>.k-mod{justify-self:end} .k-tree>div>.k-badge{justify-self:end}
.k-tree>div.is-dim>span{color:var(--c-ink3)}
.k-tree>div>i:empty{width:12px}
/* a row without an icon has no room for one: its name follows its chevron, or the point its wire ends in */
.k-tree>div.is-bare{grid-template-columns:12px minmax(0,1fr) auto}
'''


def hexring(w, h, t):
    """A cell of the honeycomb, w across and h high, its outline t wide, as a mask."""
    def ring(d):
        return " ".join(f"{x:.2f},{y:.2f}" for x, y in ((w / 2, d * 1.1547), (w - d, h / 4 + d * .577), (w - d, h * 3 / 4 - d * .577), (w / 2, h - d * 1.1547), (d, h * 3 / 4 - d * .577), (d, h / 4 + d * .577)))
    return (f"url(\"data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 {w} {h}'%3E%3Cpolygon points='{ring(t / 2)}' fill='none' stroke='%23fff' stroke-width='{t}'/%3E%3C/svg%3E\")")


def tap(way):
    """A row's tap off its list's wire, 31 by 14, as a mask: plain, with a contact that is open or closed, or dashed."""
    ring = "<circle cx='17.5' cy='7' r='2'/><circle cx='26' cy='7' r='2'/>"
    lines = {"plain": "<path d='M11.5,7H28'/>", "open": f"<path d='M11.5,7H15.5M28,7H31M19.3,5.9L26,1.2'/>{ring}", "closed": f"<path d='M11.5,7H15.5M19.5,7H24M28,7H31'/>{ring}",
             "dashed": "<path d='M11.5,7H28' stroke-dasharray='2 2.2'/>"}[way]
    return ("url(\"data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 31 14'%3E" + (f"<g fill='none' stroke='#fff'>{lines}</g><circle cx='11.5' cy='7' r='2' fill='#fff'/>")
            .replace("#", "%23").replace("<", "%3C").replace(">", "%3E") + "%3C/svg%3E\")")


CSS = CSS.replace("__SWITCH_CSS__", wires.switch_css())
CSS = CSS.replace("__TAP__", tap("plain")).replace("__OPEN__", tap("open")).replace("__CLOSED__", tap("closed")).replace("__DASHED__", tap("dashed"))
CSS = CSS.replace("__HEXRING30__", hexring(30, 34, 1)).replace("__HEXRING__", hexring(14, 16, 1.2))


def wires(rows):
    """The wires of a tree, a row's part of them each as layers of a background. `rows`: (its depth, whether it can be opened, whether it is open,
    whether it has an icon, whether it is live). A row's chevron is 12 wide from 8 + 14 depth, its icon 16 from 18 further where it has one, its name
    after it; the wire of a group goes down from under its chevron's middle, and each of its own is tapped from it: to its chevron, to its icon, or,
    with neither, to its name with a point at the end. The tap of a live one, what runs now, is lit warm from its junction on."""
    w, out = "color-mix(in srgb,var(--k-chrome2) 50%,transparent)", []
    line = lambda x, y, dx, dy, w=w: f"linear-gradient({w},{w}) {x}px {y}/{dx} {dy} no-repeat"  # noqa: E731
    dot = lambda x, w=w: f"radial-gradient(circle at 2.5px 2.5px,{w} 2px,transparent 2.5px) {x}px 10px/5px 5px no-repeat"  # noqa: E731
    for i, (d, can, is_open, icon, live) in enumerate(rows):
        parts = []
        if live:
            hot = "var(--c-hot)"
            parts += [dot(14 * d - 2, hot), line(14 * d, "12px", "24px" if icon else "16px", "1px", hot)]
        for k in range(1, d + 1):
            more = next((r[0] == k for r in rows[i + 1:] if r[0] <= k), False)
            if more or k == d:
                parts.append(line(14 * k, "0", "1px", "100%" if more else "12px"))
        if d:
            to = 14 * d + (6 if can else 24 if icon else 16)
            parts.append(line(14 * d, "12px", f"{to - 14 * d}px", "1px"))
            if not can and not icon:
                parts.append(dot(to - 1))
        if can and is_open and i + 1 < len(rows) and rows[i + 1][0] > d:
            parts.append(line(14 * d + 14, "18px", "1px", "6px"))
        out.append(",".join(parts))
    return out


def tree(rows):
    """The markup of a tree's rows with their wires: each row as the generators write it, `<div style="--d:N"`, then a chevron or an empty `<i>`, then an
    icon or an empty `<i>`."""
    of = []
    for r in rows:
        m = re.match(r'<div style="--d:(\d+)"[^>]*>(<i></i>|<svg.*?</svg>)(<i></i>|<svg.*?</svg>)', r, flags=re.S)
        of.append((int(m[1]), m[2] != "<i></i>", "chevron-down" in m[2], m[3] != "<i></i>", "is-live" in r[:m.start(2)]))
    out = []
    for r, w, o in zip(rows, wires(of), of):
        if not o[3]:
            # (its icon's place gone with it)
            r = re.sub(r'^(<div [^>]*>(?:<i></i>|<svg.*?</svg>))<i></i>', r"\1", r, count=1, flags=re.S)
            r = r.replace(' class="', ' class="is-bare ', 1) if re.match(r'<div [^>]*class="', r) else r.replace("<div ", '<div class="is-bare" ', 1)
        out.append(re.sub(r'^<div ((?:class="[^"]*" )?)style="--d:(\d+)"', lambda m, w=w: f'<div {m[1]}style="--d:{m[2]}{";--wires:" + w if w else ""}"', r))
    return out


def on_colour(c):
    """The ink for a number on a state's colour: dark on a light one."""
    r, g, b = (int(c[i:i + 2], 16) / 255 for i in (1, 3, 5))
    return "#04121a" if .2126 * r ** 2.2 + .7152 * g ** 2.2 + .0722 * b ** 2.2 > .22 else "#fff"


def comb(pal, on, off=(), attrs="", per=16, first=0, hand=None, changed=(), focus=False):
    """The states of a rule as a honeycomb: its colours, which are on, which cannot be turned; where one is chosen from them, the one in hand, and
    those whose colour is changed; `focus`: the keys are on it."""
    n = len(pal)
    out = []
    for i, c in enumerate(pal):
        r, k = divmod(i, per)
        out.append(f'<span class="k-chip{" is-on" if i in on else ""}{" is-off" if i in off else ""}{" is-hand" if i == hand else ""}{" is-changed" if i in changed else ""}" style="--st:{c};--ink:{on_colour(c)};left:{k * 30 + (r % 2) * 15}px;top:{r * 26}px"><b>{i + first}</b></span>')
    rows = (n + per - 1) // per
    return f'<span class="k-comb{" is-keyed" if focus else ""}" style="width:{min(n, per) * 30 + (15 if rows > 1 else 0)}px;height:{(rows - 1) * 26 + 34}px"{attrs}>' + "".join(out) + "</span>"


# ---- shadcn/ui's components, where each starts and what it is in the kit ----------------------------------------------
# (shadcn/ui's name, egui_component's module it starts from or "", the kit's piece, state, what for here)
# state: "kit" a piece of the kit before the controls; "drawn" drawn with the controls; "to draw" not drawn yet;
# "no" not needed here, and why
MAP = (
    ("Accordion", "accordion", ".k-fold", "drawn", "a group of settings that folds"),
    ("Alert dialog", "dialog, modal", ".k-ask", "drawn", "the questions that cannot wait: a key two actions want, putting every setting back"),
    ("Alert", "", ".k-note", "drawn", "a line about the place: what the display is, why a setting has no effect here"),
    ("Aspect ratio", "", "", "no", "a layout rule, not a control"),
    ("Attachment", "", "", "no", "for chat"),
    ("Avatar", "avatar", "", "no", "the program has no people in it"),
    ("Badge", "", ".k-badge", "drawn", "a count, a kind, a state"),
    ("Breadcrumb", "", ".k-crumbs", "drawn", "where a settings page stands in the tree"),
    ("Bubble", "", "", "no", "for chat"),
    ("Button group", "", ".k-seg", "drawn", "a few choices side by side"),
    ("Button", "button, icon_button", ".k-btn, .k-tool", "drawn", "an action; a tool on the top strip"),
    ("Calendar", "calendar", "", "no", "nothing here is set by date"),
    ("Card", "card", ".k-plate", "kit", "every instrument's ground"),
    ("Carousel", "", "", "no", "nothing is browsed a slide at a time"),
    ("Chart", "", ".k-c-*", "kit", "the visuals' graphs"),
    ("Checkbox", "checkbox", ".k-check", "drawn", "one of several that may all be on"),
    ("Code block", "code", ".k-code", "drawn", "a rule's text, with all its lines as a map beside it"),
    ("Collapsible", "accordion", ".k-fold", "drawn", "the same as the accordion here"),
    ("Combobox", "select, text_edit", ".k-combo", "drawn", "a choice among many, narrowed by typing: a rule, a pattern folder"),
    ("Command", "", ".k-list.is-palette, .k-input", "drawn", "the palette"),
    ("Context menu", "menu_button", "", "no", "there are none: the right button brings up the palette, with what applies there first"),
    ("Data table", "", ".k-table.is-data", "drawn", "the keys: every action, its key and where it means that (own.keys)"),
    ("Date picker", "date_picker", "", "no", "nothing here is set by date"),
    ("Dialog", "dialog, modal", ".k-dialog", "drawn", "a window that stands alone: the screensaver's settings, as Windows asks for them (full.scr)"),
    ("Direction", "", "", "no", "the program is written left to right"),
    ("Drawer", "drawer", ".k-grip", "kit", "the drawer of patterns"),
    ("Dropdown menu", "menu_button, icon_menu_button", ".k-list.is-menu", "drawn", "the menus of the top strip, opened"),
    ("Empty", "", ".k-empty", "drawn", "a search that found nothing; and, with a spinner, what is on its way"),
    ("Field", "field, form", ".k-set", "drawn", "a setting: its name, what it changes, its control, its shipped value"),
    ("Hover card", "tooltip", ".k-tip", "kit", "the tip under the pointer"),
    ("Input group", "field, text_edit", ".k-input, .k-number", "drawn", "a field with its parts: an icon, a unit, its own small buttons"),
    ("Input OTP", "", "", "no", "the program signs nobody in"),
    ("Input", "text_edit", ".k-input", "drawn", "a name, a path, a search"),
    ("Item", "", ".k-row", "kit", "a row of a list"),
    ("Kbd", "", ".k-key", "kit", "a key between brackets"),
    ("Label", "text", ".k-set", "drawn", "a setting's name"),
    ("Marker", "", "", "no", "for chat"),
    ("Menubar", "navigation", ".k-menu", "kit", "the menus of the top strip"),
    ("Message", "", "", "no", "for chat"),
    ("Message scroller", "", "", "no", "for chat"),
    ("Native select", "select", ".k-select", "drawn", "the same as the select here"),
    ("Navigation menu", "navigation, menu_nav", ".k-menu", "kit", "the menus of the top strip"),
    ("Pagination", "", "", "no", "lists scroll"),
    ("Popover", "tooltip, menu_button", ".k-list, .k-tip", "drawn", "what comes up from a control"),
    ("Progress", "progress", ".k-prog", "kit", "work in flight"),
    ("Questionnaire", "", "", "no", "for chat"),
    ("Radio group", "segmented_control", ".k-selector", "drawn", "one of a few, each with words of its own, all in sight: one wire, a pair of holes a choice"),
    ("Resizable", "", ".k-snap", "kit", "panels are sized and snapped"),
    ("Scroll area", "scroll_area", ".k-scroll", "drawn", "a page longer than its panel"),
    ("Select", "select", ".k-select, .k-list", "drawn", "one of many"),
    ("Separator", "separator, divider", ".k-sep", "kit", "between kinds of tools"),
    ("Sheet", "drawer", ".k-plate.k-float", "kit", "a panel over the universe"),
    ("Sidebar", "navigation", ".k-tree", "drawn", "the settings' groups; the drawer of patterns"),
    ("Skeleton", "", ".k-nodata.is-coming", "drawn", "a visual whose data are on their way"),
    ("Slider", "slider", ".k-slider", "drawn", "an amount in a range, with its figure"),
    ("Sonner", "toast", ".k-toast", "drawn", "a word that comes and goes: a setting refused, a file saved"),
    ("Spinner", "", ".k-spin", "kit", "work in flight whose end is not known"),
    ("Switch", "switch", ".k-switch", "drawn", "on or off, at once"),
    ("Table", "", ".k-table", "drawn", "the drawer's rows with their heads, sorted by one of them; a visual's numbers"),
    ("Tabs", "segmented_control", ".k-tabs", "drawn", "pages of one place: no surface has any yet"),
    ("Textarea", "text_edit", ".k-area", "drawn", "words of more than a line: a pattern typed or pasted as text (no surface has any yet)"),
    ("Toast", "toast", ".k-toast", "drawn", "the same as Sonner here"),
    ("Toggle group", "segmented_control", ".k-seg", "drawn", "a few choices side by side"),
    ("Toggle", "button", ".k-tool.is-on", "kit", "a tool that stays on"),
    ("Tooltip", "tooltip", ".k-tip", "kit", "the tip under the pointer"),
    ("Trace", "", "", "no", "for chat"),
    ("Typography", "text", ".k-label, .k-body, …", "kit", "the kit's scale of type"),
)
# what the kit adds that shadcn/ui has no component for
OURS = (
    ("Figure with its unit", "slider", ".k-number", "drawn", "nits, seconds, a share, with two small steps"),
    ("The frames a second", "slider", ".k-rate", "drawn", "a scale of equal ratios, held by the common rates and the display's own, with the speed a run has left along it"),
    ("A state of the rule", "color_picker", ".k-chip", "drawn", "which states glow; a rule's colours"),
    ("Changed, and the way back", "", ".k-mod, .k-reset", "drawn", "a value that is not the shipped one, and the shipped one beside it"),
    ("What a search found", "", ".k-hl", "drawn", "teal: the cool accent of small marks"),
    ("Colour", "color_picker", ".k-colour, .k-colours", "drawn", "a rule's colours (own.colours)"),
    ("A key to bind", "text_edit", ".k-bind, .k-keycap", "drawn", "the caps of an action's key, and the field that waits for another (own.keys)"),
    ("Readings", "", ".k-facts", "drawn", "a name, a row of points, what it is now: the engines made larger"),
    ("Records", "", ".k-log, .k-meter", "drawn", "what the engines did, a junction a record on a wire, and what it took in marks"),
    ("What colours mean", "", ".k-legend, .k-hex", "drawn", "an overlay's lamp made larger, what each of its marks stands for, a tap a part"),
    ("Hint letters", "", ".k-hint", "drawn", "a flag on every control in view: its letters press it"),
    ("The panels that are closed", "", ".k-shelf", "drawn", "an island of the honeycomb, a cell a panel, while the console is closed too"),
    ("A window's own head", "", ".k-titlebar", "drawn", "a panel in a window of its own: its name, the way back, Windows' buttons, which the main window has too"),
    ("A numbered tile", "", ".k-tile", "kit", "a board of visuals under its digit"),
)


def counts():
    """How many of shadcn/ui's components are drawn, were pieces before, are to draw, are not needed."""
    out = {}
    for _, _, _, st, _ in MAP:
        out[st] = out.get(st, 0) + 1
    return out


def map_rows():
    """The map as table rows for the specification and the kit's page."""
    names = {"kit": "a piece already", "drawn": "drawn", "to draw": "to draw", "no": "not needed"}

    def cell(cls):
        return ", ".join(f"<code>{c.strip()}</code>" for c in cls.split(",")) if cls else ""

    def row(name, start, cls, st, what):
        mod = ", ".join(f"<code>{m.strip()}</code>" for m in start.split(",")) if start else "—"
        return f'<tr class="m-{st.replace(" ", "-")}"><td>{name}</td><td>{mod}</td><td>{cell(cls)}</td><td>{names[st]}</td><td>{what}</td></tr>'
    return "".join(row(*r) for r in MAP), "".join(row(*r) for r in OURS)


# the specimen's: a universe at 240 frames a second on a display of 500 Hz
RATE = {"fps": 240, "name": "240", "beside": "", "cost": "10 % slower", "own": 500, "least": 30, "most": 2000,
        "stops": [(30, "30", "0 %"), (60, "60", "0 %"), (75, "", ""), (90, "", ""), (120, "120", "4 %"), (144, "", ""), (165, "", ""), (240, "240", "10 %"), (360, "", ""),
                  (500, "500", "21 %"), (750, "750", "45 %"), (1000, "1,000", "52 %"), (2000, "no cap", "53 %")],
        "speed": [(30, 1.0), (60, 1.0), (120, 0.96), (240, 0.9), (500, 0.79), (750, 0.55), (1000, 0.48), (2000, 0.47)]}


def rate(r, width, attrs=""):
    """The frames a second on their scale, `width` across, as the program draws them (controls/src/rate.rs, `Rate`): the rate chosen in `r`
    (`fps`, `name`, what there is `beside` it, its `cost`), the display's `own`, the `least` and the `most`, the `stops` that hold the post
    (the rate, its name, how much slower the run is) and the `speed` left at the rates measured."""
    x0, x1, over, top, base, names, losses = 56.0, width - 24.0, 9.0, 26.0, 62.0, 79.0, 94.0
    span = math.log(2000 / r["least"])
    at = lambda n: x0 + (x1 - x0) * math.log(n / r["least"]) / span  # noqa: E731

    def left(n):
        v = r["speed"]
        k = next((i for i, m in enumerate(v) if m[0] >= n - 0.01), None)
        if len(v) < 2 or k is None:
            return None
        (a, b) = (v[max(k - 1, 0)], v[k])
        return b[1] if k == 0 else a[1] + (b[1] - a[1]) * (n - a[0]) / (b[0] - a[0])
    ticks, x = {True: "", False: ""}, x0
    while x <= x1:
        h = left(r["least"] * math.exp(span * (x - x0) / (x1 - x0)))
        h = 6.0 if h is None else max(36.0 * h, 2.0)
        ticks[x <= at(r["fps"])] += f"M{x:.1f} {base - h:.1f}h1.4V{base:g}h-1.4z"
        x += 5.8
    mark = lambda x, y0, y1, w: f"M{x - w / 2:.1f} {y0:g}h{w:g}V{y1:g}h-{w:g}z"  # noqa: E731
    digits = lambda t: t[:1].isdigit()  # noqa: E731
    wide = lambda t: 7.4 * len(t) if digits(t) else 6.2 * len(t)  # noqa: E731
    out = [f'<path d="{ticks[False]}"/><path class="is-on" d="{ticks[True]}"/>',
           '<path d="' + "".join(mark(at(n), base + 3, base + 6, 1) for n, name, _ in r["stops"] if not name) + '"/>',
           '<path class="is-named" d="' + "".join(mark(at(n), base + 3, base + 8, 1) for n, name, _ in r["stops"] if name) + '"/>',
           f'<path class="is-own" d="M{at(r["own"]) - 3.5:.1f} {top - 8:g}h7l-3.5 5z"/>',
           f'<path class="is-post" d="{mark(at(r["fps"]), top - 2, base + 3, 3)}"/>']
    # over the post what there is to say of it, and the display's own by name where there is room
    said = [(r["name"], "is-num" if digits(r["name"]) else ""), (r["beside"], "is-beside"), (r["cost"], "")]
    said = [(t, c) for t, c in said if t]
    w = sum(wide(t) for t, _ in said) + 8 * (len(said) - 1)
    mid = min(max(at(r["fps"]), w / 2), width - w / 2)
    out.append(f'<text class="is-body is-now is-mid" x="{mid:.1f}" y="{over:g}">' + "".join(f'<tspan class="{c}"{" dx=8" if k else ""}>{html.escape(t)}</tspan>' for k, (t, c) in enumerate(said)) + "</text>")
    if abs(at(r["own"]) - mid) > w / 2 + 6 + 20:
        out.append(f'<text class="is-mid" x="{at(r["own"]):.1f}" y="{over:g}">display</text>')
    ends = (r["stops"][0][0], r["stops"][-1][0])
    taken = []
    for n, name, loss in sorted((t for t in r["stops"] if t[1]), key=lambda t: (t[0] != r["own"], t[0] != r["fps"], t[0] not in ends)):
        x, half = min(at(n), width - wide(name) / 2), wide(name) / 2
        if any(abs(x - b) < half + h + 6 for b, h in taken):
            continue
        taken.append((x, half))
        now = " is-now" if n == r["fps"] else ""
        out.append(f'<text class="is-body is-mid{" is-num" if digits(name) else ""}{now}" x="{x:.1f}" y="{names:g}">{html.escape(name)}</text>')
        if loss:
            out.append(f'<text class="is-mid{now}" x="{x:.1f}" y="{losses:g}">{html.escape(loss)}</text>')
    out.append(f'<text x="0" y="{names:g}">a second</text>' + (f'<text x="0" y="{losses:g}">slower</text>' if any(t[2] for t in r["stops"]) else ""))
    mod = " is-mod" if r["fps"] != r["own"] else ""
    return f'<svg class="k-rate{mod}" width="{width}" height="102" viewBox="0 0 {width} 102"{attrs}>' + "".join(out) + "</svg>"


def specimens(ic, pal):
    """The controls on the kit's page: one block, every piece in a state that shows it; `pal` the colours of the
    rule whose states the chips are (Hutton32's)."""
    return (
        '<div style="display:grid;gap:14px;width:520px">'
        f'<div class="k-input k-large is-caret">{ic("list-filter")}<span>glow</span><small>1 of 6</small><i class="is-up"></i><i class="is-down"></i><i>{ic("x")}</i></div>'
        f'<div style="display:flex;gap:10px"><div class="k-input" style="flex:1"><span data-hint="A folder of patterns"></span></div>'
        f'<div class="k-input is-mono" style="flex:1">{ic("folder")}<span>research\\patterns</span></div></div>'
        '<div style="display:flex;align-items:center;gap:14px"><span class="k-switch is-on"></span><span class="k-switch"></span><span class="k-switch is-off"></span>'
        '<span class="k-check is-on"></span><span class="k-check"></span><span class="k-check is-some"></span><span class="k-radio is-on"></span><span class="k-radio"></span></div>'
        '<div style="display:flex;align-items:center;gap:12px"><span class="k-slider is-mod" style="--v:50%;--s:62.5%"><i></i><b></b><u></u></span>'
        '<span class="k-number is-mod"><b>240</b><small>nits</small><i></i></span></div>'
        f'<div style="display:flex;align-items:flex-start;gap:12px"><div style="display:grid;gap:4px"><span class="k-select"><span>by kind</span><small>1/3</small>{ic("chevron-down")}</span>'
        '<div class="k-list" style="min-width:150px"><div class="is-chosen is-on"><span>by kind</span></div><div><span>by depth</span></div><div><span>one colour</span></div></div></div>'
        '<div style="display:grid;gap:10px"><span class="k-seg"><span class="is-on">faint</span><span>hidden</span></span>'
        '<div style="display:flex;gap:8px"><span class="k-btn is-main">Show the test card</span><span class="k-btn">Put back</span></div>'
        '<div style="display:flex;gap:8px"><span class="k-btn is-quiet">Cancel</span><span class="k-btn is-line k-small">Changed</span><span class="k-btn is-warn k-small">Put every setting back</span></div>'
        '<div style="display:flex;gap:6px;align-items:center"><span class="k-badge">40</span><span class="k-badge is-cool">3</span><span class="k-badge is-hot">2 changed</span><span class="k-mod"></span>'
        '<span class="k-reset">280 nits as shipped <span class="k-btn k-small">Put back</span></span></div></div></div>'
        + rate(RATE, 520) +
        comb(pal[9:19], set(range(10)) - {4, 5}, first=9) +
        f'<div class="k-crumbs"><span>Visuals</span>{ic("chevron-right")}<span>The rule as a circuit</span>{ic("chevron-right")}<span>Network</span>{ic("chevron-right")}<span>Colours</span></div>'
        f'<div class="k-fold">{ic("chevron-down")}What changed <small>3</small></div>'
        f'<div class="k-set is-mod" style="--ctl-w:200px;--back-w:120px"><div>{ic("sunrise")}<b>Paper white</b><span>Everything that is not lit, together</span></div>'
        '<div><span class="k-slider is-mod" style="--v:50%;--s:62.5%"><i></i><b></b><u></u></span></div><div><span class="k-reset">280 as shipped</span></div></div>'
        f'<div class="k-set is-hit" style="--ctl-w:200px;--back-w:120px"><div>{ic("circuit-board")}<b>Wires that <span class="k-hl">glow</span></b><span>A wire carrying a one for more than this share of the word</span></div>'
        '<div><span class="k-slider" style="--v:75%"><i></i><b></b></span></div><div></div></div>'
        f'<div class="k-note">{ic("sun")}<span><b>This display:</b> HDR, a peak of 1037.5 nits, SDR white 280</span></div>'
        '<div class="k-tabs"><span class="is-on">Settings</span><span>Keys <span class="k-badge">95</span></span><span>Files</span></div>'
        f'<div style="display:grid;grid-template-columns:1fr 1fr"><div class="k-empty">{ic("list-filter", "k-large")}<b>No setting’s name holds “glw”</b><span>Esc clears the field</span></div>'
        '<div class="k-empty is-work"><i class="k-spin k-large"></i><b>Reading the library</b><span>A moment, the first time</span></div></div>'
        '<div class="k-doing"><i class="k-spin"></i>Laying out 342 gates</div>'
        "</div>")
