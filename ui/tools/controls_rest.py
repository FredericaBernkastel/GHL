"""The kit's controls, the rest: what the kit lacked when the program's surfaces were to be made of it alone.

ui/tools/kit.py takes from here their CSS (after the controls' own, ui/tools/controls.py) and their specimens on the kit's
page, a numbered figure each. They are shadcn/ui's that were left to draw (a combobox, words of more than a line, code, tables,
dialogs, a word that comes and goes), what the kit has of its own beside them (a colour, a key to bind), what the program's
surfaces needed and no drawing had (a menu and the palette, opened; hint letters; the panels that are closed; the engines'
readings and records; an overlay's legend; the head of a panel in a window of its own), and how a control looks under the
pointer, pressed, with the keyboard's focus, changed, and where it cannot be used now.

They are drawn in the language of the instruments the main window has: a list hangs on a bus and a row is tapped from it; what
is on is a closed contact; what is left out hangs by a dashed wire; a scale has ticks and a needle; a table's heads stand on a
ruler; a duration is a stretch of marks; the thing in hand is bracketed as a target is.

Nothing in the specimens is made up:

    the registry's key table (ui/spec.html)         every command, its icon, its key and where it means that
    ui/src/app/palette.rs, `score`                  what the palette finds, and in what order (`score()` here)
    ghl/src/rule/generated/Hutton32b.rule           a rule's text, and the map of all its lines
    research/golly/Rules, research/hutton32-computer the rules and the patterns by their names, as they are on disk
    research/logs/2026-12-25/frame-rate/page.txt    what each frame rate costs, as the program measured it
    `playbench squares.rle --config cpu --seconds 4 --every 0.5` (2026-12-25), its last line
                                                    the engines' readings (READINGS)
    GHL_TRACE=1 of the same                         the engines' records (RECORDS)
    ui/src/settings.rs, `Entry::shipped`            the screensaver's list
"""
import html
import json
import math
import os
import re

import pictos
import wires

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.normpath(os.path.join(HERE, "..", ".."))

CSS = r'''
/* ---- controls, the rest -------------------------------------------------------------------------------------------------
   A control has five states besides its value, the same in all of them. Under the pointer (.is-over) its fill goes up the
   ladder of strengths and its edges are marked as a target's are; a warm fill goes paler. Pressed (.is-down) it is a label
   bar for as long as the button is down: three quarters strong, its words the ground's; a warm fill goes deeper. With the
   keyboard's focus it has the focus's hairline (.k-focus). Changed from what the program ships, its value is warm (.is-mod).
   Where it cannot be used now (.is-off) it is at four tenths, and its tip says why -------------------------------------------- */
:is(.k-input,.k-area,.k-bind):is(:hover,.is-over):not(.is-off){--f:color-mix(in srgb,var(--k-chrome) var(--k-s4),transparent);--n:100%}
:is(.k-select,.k-number,.k-colour):is(:hover,.is-over):not(.is-off){background-color:color-mix(in srgb,var(--k-chrome) var(--k-s4),transparent)}
.k-select:is(:hover,.is-over)>.k-icon,.k-number:is(:hover,.is-over)>small{color:var(--c-ink2)} .k-number:is(:hover,.is-over):not(.is-off){--d:var(--c-glow)}
.k-btn:is(:hover,.is-over){--f:color-mix(in srgb,var(--k-chrome) var(--k-s5),transparent);--e:var(--c-glow);--m:12px}
.k-btn:is(:active,.is-down){--f:color-mix(in srgb,var(--k-chrome) var(--k-s6),transparent);--e:var(--c-glow);--m:200px;color:var(--c-bg)}
.k-btn.is-quiet:is(:hover,.is-over){--f:color-mix(in srgb,var(--k-chrome) var(--k-s3),transparent);color:var(--c-ink)}
.k-btn.is-line:is(:hover,.is-over){--f:color-mix(in srgb,var(--k-chrome) var(--k-s3),transparent);--m:200px}
.k-btn.is-warn:is(:hover,.is-over){--f:color-mix(in srgb,var(--c-warn) 34%,transparent);--e:var(--c-warn)} .k-btn.is-warn:is(:active,.is-down){--f:var(--c-warn);color:var(--c-bg)}
.k-btn.is-main:is(:hover,.is-over){--f:color-mix(in srgb,var(--c-hot),#fff 18%);--e:#fff;color:var(--c-bg)} .k-btn.is-main:is(:active,.is-down){--f:color-mix(in srgb,var(--c-hot),#000 18%)}
.k-seg>span.is-on:is(:hover,.is-over){background:color-mix(in srgb,var(--c-hot),#fff 18%)} :is(.k-tool.is-on,.k-seg>span.is-on):is(:active,.is-down){background:color-mix(in srgb,var(--c-hot),#000 18%)}
.k-btn.is-off:is(:hover,:active){--f:color-mix(in srgb,var(--k-chrome) var(--k-s4),transparent);--m:7px;color:var(--c-ink)}
.k-btn>.k-key{margin-left:2px} .k-btn:is(:active,.is-down)>.k-key,.k-btn.is-main>.k-key{color:inherit} .k-btn:is(:active,.is-down)>.k-key:is(::before,::after),.k-btn.is-main>.k-key:is(::before,::after){color:inherit;opacity:.6}
.k-btn.k-small>.k-key{font-size:var(--k-t-cap)}
.k-tool:is(:hover,.is-over):not(.is-off){--e:var(--c-glow);--f:color-mix(in srgb,var(--k-chrome) var(--k-s4),transparent);color:var(--c-ink);background:linear-gradient(225deg,transparent calc(.7071*var(--ctr)),var(--e) 0 calc(.7071*var(--ctr) + 1px),transparent 0),linear-gradient(var(--e),var(--e)) 0 0/7px 1px no-repeat,linear-gradient(var(--e),var(--e)) 0 0/1px 7px no-repeat,
  linear-gradient(var(--e),var(--e)) 0 100%/7px 1px no-repeat,linear-gradient(var(--e),var(--e)) 0 100%/1px 7px no-repeat,linear-gradient(var(--e),var(--e)) 100% 100%/7px 1px no-repeat,linear-gradient(var(--e),var(--e)) 100% 100%/1px 7px no-repeat,var(--f)}
.k-tool.is-on:is(:hover,.is-over){--e:#fff;--f:color-mix(in srgb,var(--c-hot),#fff 18%);color:var(--c-bg)}
.k-tool:is(:active,.is-down):not(.is-on,.is-off){background:color-mix(in srgb,var(--k-chrome) var(--k-s6),transparent);color:var(--c-bg)}
/* a tool among small things: the field's height, its icon of 14 */
.k-tool.k-small{width:var(--k-field);height:var(--k-field);--ctr:6px} .k-tool.k-small>.k-icon{width:14px;height:14px}
.k-seg>span:is(:hover,.is-over):not(.is-on){background:color-mix(in srgb,var(--k-chrome) 40%,transparent);color:var(--c-ink)}
__SWITCH_OVER__
.k-slider:is(:hover,.is-over):not(.is-off)>b{--n:#fff} .k-slider:is(:active,.is-down):not(.is-off)>b{--n:#fff;width:4px;translate:-2px 0}
.k-chip:is(:hover,.is-over):not(.is-off)::before{opacity:1;background:#fff} .k-chip:is(:hover,.is-over):not(.is-off,.is-on){color:var(--c-ink)}
.k-tabs>span:is(:hover,.is-over):not(.is-on){color:var(--c-ink2)} .k-fold:is(:hover,.is-over)>.k-icon{color:var(--c-ink)}
.k-tree>div:is(:hover,.is-over):not(.is-on){background:color-mix(in srgb,var(--k-chrome) var(--k-s1),transparent)} .k-tree>div.is-on:is(:hover,.is-over){--e:#fff;--f0:60%;--f1:30%}
/* a numbered tile a step stronger, one with nothing under it readable, the one in use paler */
.k-tile:is(:hover,.is-over){background:color-mix(in srgb,var(--k-chrome) var(--k-s6),transparent)} .k-tile.is-off:is(:hover,.is-over){background:color-mix(in srgb,var(--k-chrome) var(--k-s4),transparent);color:var(--c-ink)}
.k-tile.is-on:is(:hover,.is-over){background:color-mix(in srgb,var(--c-hot),#fff 18%)} .k-tile:is(:active,.is-down){background:var(--c-glow);color:var(--c-bg)} .k-tile.is-on:is(:active,.is-down){background:color-mix(in srgb,var(--c-hot),#000 18%)}
.k-scroll.is-over{width:5px;background:color-mix(in srgb,var(--k-chrome2) 85%,transparent)}

/* the focus's hairline on a thing with a corner cut goes along the cut: the line across the corner is drawn in the fill, for the ring
   is cut with the corner. A switch, a state and a mark with its words, whose own marks are where the ring would be, have it outside them */
.k-focus:is(.k-input,.k-area,.k-bind){--n:0px} .k-focus:is(.k-input,.k-select,.k-area,.k-bind,.k-tool,.k-tile,.k-colour)::before{content:"";position:absolute;right:0;top:0;width:calc(var(--ctr) + 1px);height:calc(var(--ctr) + 1px);z-index:2;pointer-events:none;
  background:linear-gradient(225deg,transparent calc(.7071*var(--ctr)),var(--c-accent) 0 calc(.7071*var(--ctr) + 1px),transparent 0)}
.k-btn.k-focus{--e:var(--c-accent);--m:400px} .k-btn.k-focus::after{opacity:1}
.k-focus:is(.k-switch,.k-chip,.k-pick){outline:1px solid var(--c-accent);outline-offset:3px} .k-focus:is(.k-chip,.k-pick)::after{padding:0;-webkit-mask:none;mask:none} .k-pick.k-focus::after{content:none}
.k-chip.k-focus::after{inset:3px;width:auto;height:auto;background:var(--st)}
.k-seg.is-off,.k-select.is-off,.k-number.is-off,.k-pick.is-off{opacity:.4}

/* a mark with its words: a cell or a ring, seven before them; they answer to the pointer as one */
.k-pick{display:inline-flex;align-items:center;gap:7px;vertical-align:middle;font:500 var(--k-t-body)/1.2 var(--c-font);color:var(--c-ink2);white-space:nowrap}
.k-pick.is-on{color:var(--c-ink)} .k-pick:is(:hover,.is-over):not(.is-off){color:var(--c-ink)} .k-pick:is(:hover,.is-over):not(.is-off)>.k-check:not(.is-on)::before{background:var(--c-glow)} .k-pick:is(:hover,.is-over):not(.is-off)>.k-check.is-on::before{background:#fff}
.k-pick>.k-radio{vertical-align:0} .k-picks{display:flex;flex-wrap:wrap;gap:8px 17px}
/* a power, raised as the drawings raise one; a name, code and a key keep their digits in their own face */
.k-up{font-family:var(--c-num);font-size:.64em;font-weight:400;line-height:0;vertical-align:.55em} .k-up .k-n{font:inherit}
:is(.k-file,.k-code,.k-area,.k-key,.k-keycap,.k-hint,.k-input.is-mono,.k-select>small) .k-n{font:inherit} :is(.k-table td.is-num,.k-log b,.k-colour,.k-percent) .k-n{font-size:1em}
/* a slider with the ends of its range written under it */
.k-range{display:grid;gap:4px;flex:1;min-width:120px;padding-top:6px} .k-range>span:last-child{display:flex;justify-content:space-between}
.k-range small{font:500 var(--k-t-cap)/1 var(--c-font);color:var(--c-ink3)}
/* a share or a time in a row of marks, two in three of them filled as the dial's inner ring is */
.k-meter{display:inline-block;flex:none;width:72px;height:6px;vertical-align:middle;background:repeating-linear-gradient(90deg,var(--e,var(--c-holo2)) 0 2px,transparent 2px 3px) 0 0/var(--v,0%) 100% no-repeat,
  repeating-linear-gradient(90deg,color-mix(in srgb,var(--k-chrome) 35%,transparent) 0 2px,transparent 2px 3px)}
/* a key as it is on the desk: a cap with two corners cut and a hairline round it */
.k-keycap{display:inline-grid;place-items:center;box-sizing:border-box;min-width:21px;height:19px;padding:0 6px;--c:4px;--b:color-mix(in srgb,var(--k-chrome2) 75%,transparent);font:600 var(--k-t-cap)/1 var(--c-font);color:var(--c-glow);white-space:nowrap;
  background:linear-gradient(225deg,transparent calc(.7071*var(--c)),var(--b) 0 calc(.7071*var(--c) + 1px),transparent 0),linear-gradient(45deg,transparent calc(.7071*var(--c)),var(--b) 0 calc(.7071*var(--c) + 1px),transparent 0),
    linear-gradient(var(--b),var(--b)) 0 0/100% 1px no-repeat,linear-gradient(var(--b),var(--b)) 0 100%/100% 1px no-repeat,linear-gradient(var(--b),var(--b)) 0 0/1px 100% no-repeat,linear-gradient(var(--b),var(--b)) 100% 0/1px 100% no-repeat,color-mix(in srgb,var(--k-chrome) var(--k-s3),transparent);
  clip-path:polygon(0 0,calc(100% - var(--c)) 0,100% var(--c),100% 100%,var(--c) 100%,0 calc(100% - var(--c)))}
.k-keycap+.k-keycap{margin-left:3px} .k-keycap.is-mod{color:var(--c-hot);--b:var(--c-hot)} .k-keycap.is-wrong{color:var(--c-warn);--b:var(--c-warn)}
.k-keycap.is-large{min-width:44px;height:40px;--c:8px;font-size:20px;font-weight:500}

/* a field being typed into: a caret of two pixels, lit; what is selected on the focus's colour; and what is wrong with it, said under it */
.k-input .is-sel{background:color-mix(in srgb,var(--c-accent) 26%,transparent)} .k-caret{display:inline-block;width:2px;height:1.2em;margin:0 -1px 0 0;vertical-align:-.25em;background:var(--c-accent);filter:drop-shadow(0 0 3px var(--c-accent));animation:k-blink 1.1s steps(1,end) infinite}
@keyframes k-blink{0%,60%{opacity:1}61%,100%{opacity:.15}}
.k-why{display:flex;align-items:center;gap:6px;margin-top:5px;font:500 var(--k-t-cap)/1.2 var(--c-font);color:var(--c-warn)} .k-why>.k-icon{width:12px;height:12px}
/* words of more than a line: the field, as high as its lines, a ruler of them down its left */
.k-area{position:relative;box-sizing:border-box;padding:8px 14px 8px 24px;--ctr:8px;--f:color-mix(in srgb,var(--k-chrome) var(--k-s3),transparent);--t:color-mix(in srgb,var(--k-chrome2) 60%,transparent);
  background:repeating-linear-gradient(var(--t) 0 1px,transparent 1px 15px) 0 15px/7px 100% no-repeat,linear-gradient(color-mix(in srgb,var(--k-chrome2) 25%,transparent) 0 0) 14px 0/1px 100% no-repeat,var(--f);
  clip-path:polygon(0 0,calc(100% - var(--ctr)) 0,100% var(--ctr),100% 100%,0 100%);font:400 11.5px/15px var(--c-mono);color:var(--c-ink);white-space:pre}
/* words as they were written: lines numbered on a ruler, a line's kind in its colour; at the right the whole text as a map, a stretch of it a line,
   as long as its lines are and in the colour of what they are, and on it the stretch that is shown */
.k-code{position:relative;box-sizing:border-box;display:grid;grid-template-columns:minmax(0,1fr) auto;gap:12px;padding:6px 8px 6px 0;overflow:hidden;background:color-mix(in srgb,var(--k-chrome) var(--k-s2),transparent)}
.k-code>div{min-width:0;background:repeating-linear-gradient(color-mix(in srgb,var(--k-chrome2) 45%,transparent) 0 1px,transparent 1px 15px) 0 7px/4px 100% no-repeat}
.k-code>div>div{display:grid;grid-template-columns:38px minmax(0,1fr);gap:10px;height:15px;white-space:pre;overflow:hidden}
.k-code>div>div>b{font:400 10.5px/15px var(--c-num);color:var(--c-ink3);text-align:right} .k-code>div>div>code{padding:0;border-radius:0;background:none;font:400 11.5px/15px var(--c-mono);color:var(--c-ink2);overflow:hidden;text-overflow:ellipsis}
.k-code .is-note{color:var(--c-ink3);--k:var(--c-ink3)} .k-code .is-head{color:var(--c-hot);--k:var(--c-hot)} .k-code .is-value{color:var(--c-ink)} .k-code .is-name{color:var(--c-cool2);--k:var(--c-cool2)} .k-code .is-line{color:var(--c-holo2);--k:var(--c-holo2)} .k-code .is-text{--k:var(--c-ink2)}
.k-code>svg{align-self:stretch;overflow:visible} .k-code>svg rect{fill:var(--k,var(--c-holo2));fill-opacity:.75} .k-code>svg path{fill:none;stroke:var(--c-glow)}

/* a menu, opened: the list with each command's icon and key; a switch is a contact in its tap, closed where it is on; a command that cannot run says why */
.k-list.is-menu>div{grid-template-columns:31px 16px minmax(0,1fr) auto;padding-right:16px}
.k-list>div>.k-icon{width:16px;height:16px;color:var(--c-holo2)} .k-list>div>.k-key{font-size:var(--k-t-cap)} .k-list>div:is(.is-on,:hover,.is-over):not(.is-off)>.k-icon{color:var(--c-glow)}
.k-list>div>span>small{margin-left:8px;font:600 var(--k-t-cap)/1 var(--c-font);color:var(--c-ink3)}
.k-list>div.is-off>:is(.k-icon,.k-key){color:var(--c-ink3)}
/* the palette, opened: the matches under its field on the same bus, the letters found in teal, each with the menu it is of; a line at its head
   where a command asks for a value, and at its foot how many there are and the keys it answers to */
.k-list.is-palette{--tail:52px} .k-list.is-palette>div{grid-template-columns:31px 20px minmax(0,1fr) auto 86px;gap:9px;height:30px;padding-right:16px;font-size:var(--k-t-label)}
.k-list.is-palette>div>.k-icon{width:20px;height:20px} .k-list.is-palette>div>.k-tag{font-size:9px} .k-list.is-palette>div>:last-child{justify-self:end}
.k-list>div>span.k-file{font:400 11.5px/1 var(--c-mono);color:var(--c-holo2)} .k-list>div.is-on>span.k-file{color:var(--c-ink)}
.k-list>header{display:flex;align-items:baseline;gap:9px;padding:3px 16px 8px 40px;font:500 var(--k-t-body)/1.25 var(--c-font);color:var(--c-ink3)} .k-list>header>b{font-weight:600;color:var(--c-ink)}
.k-list>footer{position:relative;display:flex;align-items:center;gap:15px;height:28px;margin:9px 0 -9px;padding:0 24px 0 40px;font:600 var(--k-t-cap)/1 var(--c-font);color:var(--c-ink3);box-shadow:inset 0 1px 0 color-mix(in srgb,var(--k-chrome2) 30%,transparent)}
.k-list>footer>span:first-child{flex:1} .k-list>footer>span:not(:first-child){color:var(--c-ink2)} .k-list>footer .k-key{font-size:var(--k-t-cap)}
/* a choice among many, narrowed by typing: the field takes the select's place, its matches under it */
.k-combo{display:grid;gap:3px;width:max-content}
/* the letters that name a control: a flag on a stem at its corner; what is typed of them is warm */
.k-hint{position:absolute;z-index:4;display:inline-flex;align-items:center;height:14px;padding:0 5px 0 4px;background:var(--c-glow);color:var(--c-bg);font:700 var(--k-t-cap)/1 var(--c-font);letter-spacing:.04em;white-space:nowrap;clip-path:polygon(0 0,100% 0,calc(100% - 4px) 100%,0 100%)}
.k-hint>b{font-weight:700;color:#A8481C} .k-stem{position:absolute;z-index:4;width:1px;background:var(--c-glow)}

/* a table: heads as tags on a ruler, a longer mark where each column begins; rows of 24 parted by points; numbers up to the right in their own
   face, a share beside its number in marks. One a person works (.is-data) sorts by the head that is pressed; its row in hand is bracketed */
.k-table{border-collapse:separate;border-spacing:0;font:500 var(--k-t-body)/1.15 var(--c-font);color:var(--c-ink);--w:color-mix(in srgb,var(--k-chrome2) 60%,transparent)}
.k-table th{height:26px;padding:0 0 7px 18px;font:600 var(--k-t-cap)/1 var(--c-font);letter-spacing:.06em;text-transform:uppercase;text-align:left;vertical-align:bottom;color:var(--c-ink3);white-space:nowrap;
  background:linear-gradient(var(--w),var(--w)) 0 100%/100% 1px no-repeat,repeating-linear-gradient(90deg,var(--w) 0 1px,transparent 1px 8px) 0 calc(100% - 1px)/100% 3px no-repeat,linear-gradient(var(--c-glow),var(--c-glow)) 0 100%/1px 7px no-repeat}
.k-table th>.k-icon{width:10px;height:10px;margin-left:4px;vertical-align:-1px} .k-table th.is-on{color:var(--c-ink)} .k-table.is-data th:is(:hover,.is-over){color:var(--c-ink2)}
.k-table td{height:24px;padding:0 0 0 18px;white-space:nowrap;vertical-align:middle;background:repeating-linear-gradient(90deg,color-mix(in srgb,var(--k-chrome2) 32%,transparent) 0 1px,transparent 1px 4px) 0 100%/100% 1px no-repeat}
.k-table :is(th,td){border:0} .k-table :is(th,td):first-child{padding-left:10px} .k-table :is(th,td):last-child{padding-right:12px}
.k-table .is-num{text-align:right} .k-table td.is-num{font:400 var(--k-t-body)/1 var(--c-num)} .k-table td.is-dim{color:var(--c-ink3)} .k-table td>.k-icon{width:16px;height:16px;margin-right:9px;vertical-align:-4px;color:var(--c-holo2)}
.k-table tr.is-on>td{--e:var(--c-glow);background:linear-gradient(var(--e),var(--e)) 0 0/var(--r,0px) 1px no-repeat,linear-gradient(var(--e),var(--e)) 0 100%/var(--r,0px) 1px no-repeat,linear-gradient(var(--e),var(--e)) 0 0/var(--r1,0px) 100% no-repeat,
  linear-gradient(var(--e),var(--e)) 100% 0/var(--q,0px) 1px no-repeat,linear-gradient(var(--e),var(--e)) 100% 100%/var(--q,0px) 1px no-repeat,linear-gradient(var(--e),var(--e)) 100% 0/var(--q1,0px) 100% no-repeat,color-mix(in srgb,var(--k-chrome) 24%,transparent)}
.k-table tr.is-on>td:first-child{--r:5px;--r1:1px} .k-table tr.is-on>td:last-child{--q:5px;--q1:1px}
.k-table tr.is-mod>td:first-child{box-shadow:inset 2px 0 0 var(--c-hot)}
.k-table.is-data tr:is(:hover,.is-over):not(.is-on)>td{background-color:color-mix(in srgb,var(--k-chrome) var(--k-s2),transparent)}
/* readings: a name, a row of points, and what it is now; a tag over each few that belong together */
.k-facts{display:grid;gap:7px;font:500 var(--k-t-body)/1.25 var(--c-font)}
.k-facts>div{display:flex;align-items:baseline;gap:8px} .k-facts>div>span{color:var(--c-ink2);white-space:nowrap} .k-facts>div>b{font-weight:500;color:var(--c-ink);white-space:nowrap}
.k-facts>div>i{flex:1;height:1px;align-self:center;translate:0 3px;background:repeating-linear-gradient(90deg,color-mix(in srgb,var(--k-chrome2) 45%,transparent) 0 1px,transparent 1px 5px)}
.k-facts>div.is-under{flex-wrap:wrap;row-gap:2px} .k-facts>div.is-under>b{flex:0 0 100%;box-sizing:border-box;padding-left:12px;white-space:normal}
.k-facts>.k-tag{display:flex;align-items:center;gap:9px;margin-top:7px} .k-facts>.k-tag:first-child{margin-top:0} .k-facts>.k-tag::after{content:"";flex:1;height:1px;background:color-mix(in srgb,var(--k-chrome2) 30%,transparent)} .k-facts>.k-tag>small{order:1;font:600 var(--k-t-cap)/1 var(--c-font);letter-spacing:0;text-transform:none;color:var(--c-ink3)}
/* records: on a wire down their left, a junction each in the colour of its kind; when, of what kind, what was done, and what it took, in marks on a
   scale of equal ratios from a tenth of a millisecond to a tenth of a second */
.k-log{position:relative;display:grid;white-space:nowrap;overflow:hidden;background:linear-gradient(color-mix(in srgb,var(--k-chrome2) 55%,transparent) 0 0) 4px 0/1px 100% no-repeat}
.k-log>div{display:grid;grid-template-columns:9px 46px 70px minmax(0,1fr) 48px 58px;gap:11px;align-items:center;height:17px}
.k-log>div::before{content:"";width:9px;height:9px;background:radial-gradient(circle at 50% 50%,var(--e,var(--c-holo2)) 2.4px,var(--c-bg) 2.8px 4px,transparent 4.4px)}
.k-log>div>b{font:400 11px/1 var(--c-num);color:var(--c-ink3);text-align:right} .k-log>div>i:not(.k-meter){font:600 var(--k-t-cap)/1 var(--c-font);font-style:normal;color:var(--e,var(--c-ink2))} .k-log .k-meter{width:48px}
.k-log>div>span{font:500 var(--k-t-body)/1.2 var(--c-font);color:var(--c-ink);overflow:hidden;text-overflow:ellipsis} .k-log>div>b:last-child{color:var(--c-ink2);padding-right:12px}
/* what an overlay's colours mean: its lamp made larger, in its cell and its family's colour; its name; what each of its marks stands for, a tap a part;
   and what the engine says of it now */
.k-legend{display:grid;gap:15px} .k-legend>div{display:grid;grid-template-columns:46px minmax(0,1fr);gap:0 12px;align-items:start}
.k-legend>div>.k-hex{grid-row:1/span 3;color:var(--e);filter:drop-shadow(0 0 3px color-mix(in srgb,var(--e) 55%,transparent))} .k-legend>div>b{padding-left:14px;font:600 var(--k-t-label)/18px var(--c-font);color:var(--c-ink)}
.k-legend ul{position:relative;margin:0;padding:0 0 0 14px;list-style:none;font:500 var(--k-t-body)/15px var(--c-font);color:var(--c-ink2)} .k-legend li{position:relative;margin:0 0 4px}
/* (the wire out of the cell's side, down past the parts, a junction each) */
.k-legend ul::before{content:"";position:absolute;left:-13px;top:7px;width:17px;height:1px;background:color-mix(in srgb,var(--e) 70%,transparent)}
.k-legend li::before{content:"";position:absolute;left:-12.5px;top:5px;width:5px;height:5px;border-radius:50%;background:var(--e)} .k-legend li:not(:last-child)::after{content:"";position:absolute;left:-10px;top:7px;bottom:-12px;width:1px;background:color-mix(in srgb,var(--e) 70%,transparent)}
.k-legend>div>small{padding-left:14px;font:500 var(--k-t-cap)/1.35 var(--c-font);color:var(--c-ink3)}

/* a window that stands alone for a while: the plate of a panel with its corners framed, a ruler under its head, what it holds, and its foot with what ends it */
.k-dialog{position:relative;box-sizing:border-box;display:grid;--w:color-mix(in srgb,var(--k-chrome2) 60%,transparent);background:linear-gradient(color-mix(in srgb,var(--k-chrome) var(--k-s2),transparent) 0 0),color-mix(in srgb,var(--c-bg) 94%,transparent);
  clip-path:polygon(var(--k-cut) 0,100% 0,100% calc(100% - var(--k-cut)),calc(100% - var(--k-cut)) 100%,0 100%,0 var(--k-cut))}
.k-dialog::before,.k-dialog::after{content:"";position:absolute;width:26px;height:26px;pointer-events:none;border:1px solid var(--k-chrome2)} .k-dialog::before{right:0;top:0;border-left:0;border-bottom:0} .k-dialog::after{left:0;bottom:0;border-right:0;border-top:0}
.k-dialog>header{position:relative;display:flex;align-items:center;gap:14px;padding:14px 16px 14px 22px;background:linear-gradient(var(--w),var(--w)) 22px 100%/calc(100% - 44px) 1px no-repeat,repeating-linear-gradient(90deg,var(--w) 0 1px,transparent 1px 8px) 22px calc(100% - 1px)/calc(100% - 44px) 3px no-repeat,
  repeating-linear-gradient(90deg,var(--w) 0 1px,transparent 1px 40px) 22px 100%/calc(100% - 44px) 7px no-repeat}
.k-dialog>header>.k-head{flex:1;font-size:24px} .k-dialog>header>.k-head>.k-icon{width:22px;height:22px} .k-dialog>header>.k-ctl{opacity:1;visibility:visible}
.k-dialog>div{padding:12px 22px 16px} .k-dialog>footer{display:flex;align-items:center;gap:10px;padding:11px 24px 12px 22px;box-shadow:inset 0 1px 0 color-mix(in srgb,var(--k-chrome2) 25%,transparent)}
.k-dialog>footer>.k-body{flex:1;color:var(--c-ink3)} .k-dialog>footer>.k-btn{min-width:96px}
/* a stretch of time in its parts, one after another, each as long as it lasts */
.k-lanes{display:flex;gap:2px;height:20px} .k-lanes>i{flex:var(--n) 1 0;display:flex;align-items:center;padding-left:7px;font:400 11px/1 var(--c-num);color:var(--c-ink2);background:color-mix(in srgb,var(--k-chrome) 34%,transparent);clip-path:polygon(0 0,calc(100% - 5px) 0,100% 50%,calc(100% - 5px) 100%,0 100%,5px 50%)}
.k-lanes>i.is-on{background:var(--c-hot);color:var(--c-bg)}

/* a question that cannot wait: a band of the warning's stripes, its mark in a cell of the honeycomb, what is asked, what comes of saying yes, an answer a button */
.k-ask{position:relative;box-sizing:border-box;display:grid;grid-template-columns:46px minmax(0,1fr);gap:0 16px;padding:18px 20px 18px 30px;--bar:var(--c-hot);--h:color-mix(in srgb,var(--bar) 45%,transparent);background:linear-gradient(225deg,transparent calc(.7071*var(--k-cut)),var(--h) 0 calc(.7071*var(--k-cut) + 1px),transparent 0),linear-gradient(var(--h),var(--h)) 0 0/100% 1px no-repeat,linear-gradient(var(--h),var(--h)) 100% 0/1px 100% no-repeat,linear-gradient(var(--h),var(--h)) 0 100%/100% 1px no-repeat,var(--k-pop);
  clip-path:polygon(0 0,calc(100% - var(--k-cut)) 0,100% var(--k-cut),100% 100%,var(--k-cut) 100%,0 calc(100% - var(--k-cut)))}
.k-ask.is-warn{--bar:var(--c-warn)}
.k-ask::before{content:"";position:absolute;left:0;top:0;bottom:0;width:10px;background:repeating-linear-gradient(-45deg,var(--bar) 0 5px,color-mix(in srgb,var(--bar) 14%,transparent) 5px 10px)}
.k-ask>.k-hex{grid-row:1/span 3;align-self:start;color:var(--bar);filter:drop-shadow(0 0 3px color-mix(in srgb,var(--bar) 55%,transparent))} .k-hex{position:relative;display:grid;place-items:center;width:46px;height:52px} .k-hex>svg:first-child{position:absolute;inset:0;width:46px;height:52px;fill:none;stroke:currentColor} .k-hex>.k-icon{width:20px;height:20px}
.k-ask>b{font:500 var(--k-t-num)/1.15 var(--c-font);color:var(--c-ink)} .k-ask>p{margin:6px 0 0;font:500 var(--k-t-body)/1.4 var(--c-font);color:var(--c-ink2)} .k-ask>p b{font-weight:600;color:var(--c-ink)}
.k-ask>span:not(.k-hex){display:flex;gap:8px;margin-top:14px} .k-ask>.k-over{grid-column:1/-1;margin:0 0 12px}
.k-ask>small{grid-column:2;margin-top:10px;font:500 var(--k-t-cap)/1.3 var(--c-font);color:var(--c-ink3)} .k-ask>small b{font-weight:600;color:var(--c-ink2)}
/* two things that want one: a change-over switch, the one that has it on the closed contact */
.k-over{display:block;overflow:visible;fill:none} .k-over text{font:600 12px var(--c-font);fill:var(--c-ink)} .k-over .is-wire{fill:none;stroke:var(--c-hot);stroke-width:1} .k-over .is-idle{fill:none;stroke:var(--k-chrome2);stroke-width:1;stroke-opacity:.8} .k-over text.is-idle{stroke:none;fill:var(--c-ink2)}

/* one of a few, all of them in sight: one wire, and as many pairs of holes; it is plugged into one of them. The supply comes from above under the page,
   lit as far as the one chosen, a tap to each and a way on to its words. Under the pointer, where the wire would go; a choice that cannot be made now has its
   holes and its wires at half their strength. Choices in an order, with short names, stand in a row (.is-row), the supply along their top */
.k-selector{position:relative;display:inline-flex;vertical-align:top;color:var(--k-chrome2);--h:color-mix(in srgb,var(--k-chrome2) 90%,transparent)} .k-selector>svg{flex:none;overflow:visible;fill:none}
.k-selector>div{display:grid;grid-auto-rows:var(--p,24px);align-items:center} .k-selector>div>span{font:500 var(--k-t-body)/1.2 var(--c-font);color:var(--c-ink2);white-space:nowrap} .k-selector>div>span.is-on{color:var(--c-ink)} .k-selector>div>span.is-over{color:var(--c-glow)} .k-selector>div>span.is-off{color:var(--c-ink3)}
.k-selector>div>span>small{display:block;margin-top:2px;font:500 var(--k-t-cap)/1.2 var(--c-font);color:var(--c-ink3)}
.k-selector.is-row{flex-direction:column} .k-selector.is-row>div{display:flex;margin-top:0} .k-selector.is-row>div>span{flex:none;text-align:center}
.k-selector.k-focus{outline:1px solid var(--c-accent);outline-offset:5px} .k-selector.k-focus::after{content:none} .k-selector.is-off{opacity:.4}

/* the message row: one sentence that comes and goes, let down from the strip by two hairlines. Its tag says of what kind it is: a word of the
   program's; work in flight, with how much of it is done; a refusal, striped: what was asked, what stopped it, what can be done next */
.k-toast{position:relative;box-sizing:border-box;display:grid;grid-template-columns:auto minmax(0,1fr) auto;gap:0 14px;align-items:center;min-height:38px;padding:9px 16px 9px 18px;--bar:var(--k-chrome2);
  --h:color-mix(in srgb,var(--bar) 45%,transparent);background:linear-gradient(-45deg,transparent 6.4px,var(--h) 0 7.4px,transparent 0),linear-gradient(45deg,transparent 6.4px,var(--h) 0 7.4px,transparent 0),linear-gradient(var(--h),var(--h)) 0 0/1px 100% no-repeat,linear-gradient(var(--h),var(--h)) 100% 0/1px 100% no-repeat,linear-gradient(var(--h),var(--h)) 0 100%/100% 1px no-repeat,var(--k-pop);
  clip-path:polygon(0 0,100% 0,100% calc(100% - 9px),calc(100% - 9px) 100%,9px 100%,0 calc(100% - 9px))}
.k-toast::before{content:"";position:absolute;left:0;top:0;right:0;height:2px;background:var(--bar)} .k-toast.is-work{--bar:var(--c-hot)} .k-toast.is-warn{--bar:var(--c-warn)}
.k-toast.is-warn::before{height:5px;background:repeating-linear-gradient(-45deg,var(--bar) 0 5px,color-mix(in srgb,var(--bar) 14%,transparent) 5px 10px)} .k-toast.is-warn{padding-top:14px}
.k-toast>.k-tag{display:inline-flex;align-items:center;gap:7px;color:color-mix(in srgb,var(--bar),var(--c-ink) 25%)} .k-toast>.k-tag>.k-icon{width:14px;height:14px}
.k-toast>span:not(.k-tag){font:500 var(--k-t-body)/1.35 var(--c-font);color:var(--c-ink)} .k-toast>span>b{font-weight:600} .k-toast>span>small{font:inherit;color:var(--c-ink3)}
.k-toast>.k-key{font-size:var(--k-t-cap)} .k-toast>.k-prog{grid-column:1/-1;margin:9px 0 2px} .k-percent{font:400 20px/1 var(--c-num);color:var(--c-ink)}
.k-drop{position:relative;padding-top:14px} .k-drop::before{content:"";position:absolute;left:30px;right:30px;top:0;height:14px;border:solid color-mix(in srgb,var(--k-chrome2) 70%,transparent);border-width:0 1px}

/* a colour: its cell and how it is written; pressed, the hues as a ring with a needle, as the dial is, the plane of the one chosen inside it with
   the lines that cross where the colour is, its three parts on their scales, and the shipped one beside it */
.k-colour{position:relative;display:inline-flex;align-items:center;gap:7px;box-sizing:border-box;height:var(--k-field);padding:0 11px 0 6px;--ctr:6px;background:color-mix(in srgb,var(--k-chrome) var(--k-s3),transparent);
  clip-path:polygon(0 0,calc(100% - var(--ctr)) 0,100% var(--ctr),100% 100%,0 100%);font:400 var(--k-t-body)/1 var(--c-num);color:var(--c-ink)}
.k-colour>i{width:14px;height:16px;background:var(--st,#000);clip-path:polygon(50% 0,100% 25%,100% 75%,50% 100%,0 75%,0 25%)} .k-colour.is-mod{color:var(--c-hot)}
.k-colours{position:relative;box-sizing:border-box;display:grid;grid-template-columns:auto 116px;gap:16px;padding:14px 16px;--w:color-mix(in srgb,var(--k-chrome2) 60%,transparent);background:repeating-linear-gradient(90deg,var(--w) 0 1px,transparent 1px 8px) 0 1px/100% 3px no-repeat,var(--k-pop);outline:1px solid color-mix(in srgb,var(--k-chrome2) 38%,transparent);outline-offset:-1px;filter:drop-shadow(0 10px 22px #000)}
.k-colours::before{content:"";position:absolute;left:0;top:0;right:0;height:1px;background:var(--c-glow)}
.k-colours>.is-ring{position:relative;width:184px;height:184px} .is-ring>svg{position:absolute;inset:0;overflow:visible} .is-ring>.is-plane{position:absolute;left:40px;top:40px;width:104px;height:104px;background:linear-gradient(transparent,#000),linear-gradient(90deg,#fff,var(--hue))}
.k-colours>div:nth-child(2){display:grid;align-content:space-between;justify-items:stretch} .k-part{display:grid;grid-template-columns:10px 1fr 24px;gap:7px;align-items:center;font:600 var(--k-t-cap)/1 var(--c-font);color:var(--c-ink3)} .k-part>.k-meter{width:auto} .k-part>b{font:400 12px/1 var(--c-num);color:var(--c-ink);text-align:right}
/* what is held of a colour while it is chosen, a line each: what it is measured in, how it comes out, and the least it may be */
.k-colours>.k-least{grid-column:1/-1;display:grid;justify-items:start;gap:4px;padding-top:9px;box-shadow:inset 0 1px 0 color-mix(in srgb,var(--k-chrome2) 30%,transparent);font:500 var(--k-t-cap)/1.2 var(--c-font);color:var(--c-ink3)}
.k-least>span{display:flex;align-items:center;gap:6px} .k-least b{font-weight:600;color:var(--c-ink)} .k-least i{width:9px;height:9px} .k-least .is-wrong,.k-least .is-wrong b{color:var(--c-warn)}
/* arrangements to choose from: each a small window, its panels where they stand, with its name and what it holds; the one in hand between corners */
.k-minis{display:flex;flex-wrap:wrap;gap:16px 14px} .k-minis>div{display:grid;gap:5px;font:500 var(--k-t-cap)/1.2 var(--c-font);color:var(--c-ink3)}
.k-minis b{display:flex;align-items:center;font:600 var(--k-t-label)/1.2 var(--c-font);color:var(--c-ink2)} .k-minis .is-on b{color:var(--c-ink)}
.k-minis b>small{display:inline-flex;align-items:center;gap:4px;margin-left:auto;font:600 var(--k-t-cap)/1 var(--c-font);color:var(--c-glow)} .k-minis b .k-icon{width:11px;height:11px}
.k-mini{display:block;background:#000;outline:1px solid color-mix(in srgb,var(--k-chrome2) 45%,transparent);outline-offset:0} .k-mini.is-more{outline:0;background:none}
.k-minis.is-keyed{--hand:var(--c-accent)} .is-on>.k-mini{--e:var(--hand,var(--c-glow));outline:0;background:linear-gradient(var(--e),var(--e)) 0 0/9px 1px no-repeat,linear-gradient(var(--e),var(--e)) 0 0/1px 9px no-repeat,linear-gradient(var(--e),var(--e)) 0 100%/9px 1px no-repeat,linear-gradient(var(--e),var(--e)) 0 100%/1px 9px no-repeat,linear-gradient(var(--e),var(--e)) 100% 0/9px 1px no-repeat,linear-gradient(var(--e),var(--e)) 100% 0/1px 9px no-repeat,linear-gradient(var(--e),var(--e)) 100% 100%/9px 1px no-repeat,linear-gradient(var(--e),var(--e)) 100% 100%/1px 9px no-repeat,#000}
/* a key to bind: the caps of the key an action has; pressed, it waits for another between the marks of a target; one that is taken here is shown with what has it */
.k-bind{position:relative;display:inline-flex;align-items:center;box-sizing:border-box;min-width:64px;height:27px;padding:0 6px;font:500 var(--k-t-body)/1 var(--c-font);color:var(--c-ink2)}
.k-bind.is-waiting{--e:var(--c-accent);padding:0 12px;color:var(--c-ink);background:linear-gradient(var(--e),var(--e)) 0 0/7px 1px no-repeat,linear-gradient(var(--e),var(--e)) 0 0/1px 7px no-repeat,linear-gradient(var(--e),var(--e)) 100% 0/7px 1px no-repeat,linear-gradient(var(--e),var(--e)) 100% 0/1px 7px no-repeat,
  linear-gradient(var(--e),var(--e)) 0 100%/7px 1px no-repeat,linear-gradient(var(--e),var(--e)) 0 100%/1px 7px no-repeat,linear-gradient(var(--e),var(--e)) 100% 100%/7px 1px no-repeat,linear-gradient(var(--e),var(--e)) 100% 100%/1px 7px no-repeat,color-mix(in srgb,var(--c-accent) 8%,transparent)}

/* a tip, led from the thing it is of: a ring where it lands and a line with one elbow. Its words wrapped at 300; why a thing cannot be used now is warm */
.k-tip{background:var(--k-pop);outline:1px solid color-mix(in srgb,var(--k-chrome2) 38%,transparent);outline-offset:-1px} .k-tip.is-long{max-width:326px} .k-tip>b>span{white-space:nowrap} .k-tip.is-long>span{white-space:normal} .k-tip>span.is-why{color:var(--c-hot)}
.k-led{position:relative;display:inline-block;padding:16px 0 0 30px} .k-led>svg{position:absolute;left:0;top:0;overflow:visible;fill:none;stroke:var(--c-glow)}
/* the panels that are closed, while the console that has their lamps is closed too: an island of the honeycomb at the foot of the window, a cell a panel, muted, for they are off; a press opens one where it was */
.k-shelf{position:relative;display:inline-block;height:44px} .k-shelf>svg:first-child{position:absolute;left:0;top:0;overflow:visible;fill:none;stroke:var(--k-chrome);stroke-opacity:.6}
.k-shelf>span{position:absolute;display:grid;place-items:center;width:20px;height:20px;color:color-mix(in srgb,var(--c-glow) 46%,transparent)} .k-shelf>span.k-tag{width:auto;color:var(--c-ink3)}
.k-shelf>span>.k-icon{width:16px;height:16px} .k-shelf>span:is(:hover,.is-over):not(.k-tag){color:var(--c-ink);filter:drop-shadow(0 0 3px var(--c-holo2))}
/* the head of a panel in a window of its own: the top strip's plate, 32 high; its icon and its name, the way back onto the board, Windows' buttons */
.k-titlebar{display:flex;align-items:center;gap:9px;box-sizing:border-box;height:32px;padding-left:12px;background:linear-gradient(color-mix(in srgb,var(--k-chrome) var(--k-s3),transparent) 0 0),var(--c-bg)}
.k-titlebar>.k-icon{width:16px;height:16px;color:var(--c-holo2)} .k-titlebar>b{flex:1;font:500 var(--k-t-label)/1 var(--c-font);color:var(--c-glow)} .k-titlebar>.k-ctl{opacity:1;visibility:visible;margin-right:10px}
.k-titlebar>svg.is-win{flex:none;fill:none;stroke:var(--k-chrome2);stroke-width:1}
@media (prefers-reduced-motion:reduce){.k-caret{animation:none}}
'''
CSS = CSS.replace("__SWITCH_OVER__", wires.SWITCH_OVER)

# ---- what the specimens are made from ---------------------------------------------------------------------------------
# the session's readings at the end of four seconds of squares.rle on the CPU's engines (playbench, 2026-12-25)
READINGS = (("speed", (("Generations a second", "22,690"), ("Cell-updates a second", "6.2 × 10^9"), ("The last stride", "36 generations in 1.81 ms"), ("Frames a second", "491"))),
            ("engines", (("Holds the state", "CPU tiles"), ("Races held", "3"), ("Won by another", "1"), ("Strides cut short", "0"), ("The GPU's engines", "not used"))))
# the engines' records of its first 0.4 s: seconds, kind, what was done, ms
RECORDS = ((0.000, "trials", "HostCells against Host from generation 0", None), (0.005, "trials", "HostCells is king in place of Host at generation 24", 0.43),
           (0.006, "races", "4 generations, recursion false, plain cells true; 4 run by HostCells", 0.61), (0.015, "trials", "Host is king in place of HostCells at generation 1,432", None),
           (0.027, "the recursion's flight", "home, at generation 1,432", 9.94), (0.075, "the recursion's flight", "2^11 generations to 8,128; next 2^8; 13 MB, 174,188 nodes", 21.42),
           (0.076, "late frames", "after the one before, generation 8,128", 22.25), (0.119, "the recursion's flight", "2^10 generations to 10,560; next 2^8; 21 MB, 270,331 nodes", 31.36),
           (0.363, "slow work", "table grown at once: 524,288 to 1,048,576 slots, 8 MB, 393,216 nodes placed", 15.32))
KIND_INK = {"late frames": "--c-warn", "slow work": "--c-hot", "races": "--c-holo2", "trials": "--c-holo2", "the recursion's flight": "--c-eng-recursion"}
LOG_KINDS = (("strides", False), ("races", True), ("trials", True), ("the recursion's flight", True), ("reclaims", True), ("the GPU", False), ("slow work", True), ("late frames", True), ("warnings", True))
SAVER = (("the 8-bit counter", "its tick, 16 a second", 10), ("32x32 movie/32x32 movie.mc", "max", 10), ("HashLife/Metacell/metapixel-galaxy.mc.gz", "4,096", 10),
         ("16x16 movie/16x16 movie.mc", "max", 10), ("soup 1440 B3/S23", "1,024", 5))


# the colours that mean something, and the plate words stand on (ui/src/look.rs, `meanings` and `PLATE`)
def meanings():
    tok = {k: v for block in json.load(open(os.path.join(ROOT, "ui", "data", "tokens.json"), encoding="utf-8")).values() for k, v in block.items()}
    s = open(os.path.join(ROOT, "ui", "src", "look.rs"), encoding="utf-8").read()
    body = s[s.index("pub fn meanings()"):]
    of = re.findall(r'\("([a-z A-Z]+)", Ink::(\w+)\((?:"(\w+)")?\)\)', body[:body.index("\n}")])
    assert len(of) == 9, of
    plate = re.search(r"PLATE: Color32 = Color32::from_rgb\(0x(\w\w), 0x(\w\w), 0x(\w\w)\)", s)
    return tuple((name, tok[f"--c-eng-{eng}" if eng else f"--c-{ink}"]) for name, ink, eng in of), "#" + "".join(plate.groups())


def score(q, label):
    """How well what is typed matches a command's name (ui/src/app/palette.rs, `score`): the lower the better, None for not at
    all; and which of the name's letters were found."""
    ql, l = q.strip().lower(), label.lower()  # noqa: E741
    run = lambda i: list(range(i, i + len(ql)))  # noqa: E731
    if l.startswith(ql):
        return 0, run(0)
    for m in re.finditer(r"[^\W_]+", l):
        if m[0].startswith(ql):
            return 10, run(m.start())
    if ql in l:
        return 20, run(l.index(ql))
    q2 = ql.replace(" ", "")
    words = list(re.finditer(r"[^\W_]+", l))
    if "".join(m[0][0] for m in words).startswith(q2):
        return 30, [m.start() for m in words[:len(q2)]]
    at, i, gaps = [], 0, 0
    for c in q2:
        while i < len(l) and l[i] != c:
            i += 1
        if i == len(l):
            return None
        gaps += bool(at) and i > at[-1] + 1
        at.append(i)
        i += 1
    return 40 + gaps, at


def esc(t):
    return html.escape(str(t), quote=False)


def lit(name, at):
    """A name with the letters found in it lit."""
    out, i = "", 0
    while i < len(name):
        j = i
        while j < len(name) and (j in at) == (i in at):
            j += 1
        out += f'<span class="k-hl">{esc(name[i:j])}</span>' if i in at else esc(name[i:j])
        i = j
    return out


def up(t):
    """2^11 as two raised eleven."""
    return re.sub(r"\^(\d+)", r'<span class="k-up">\1</span>', esc(t))


def rule_text():
    return open(os.path.join(ROOT, "ghl", "src", "rule", "generated", "Hutton32b.rule"), encoding="utf-8", errors="replace").read().replace("\r\n", "\n").rstrip("\n").split("\n")


def kind_of(t, inside):
    t = t.strip()
    return ("is-note" if t.startswith("#") else "is-head" if t.startswith("@") else "is-name" if t.startswith("var ") else "is-line" if inside and t else "")


def rule_map(t, first, shown, high):
    """Every line of a rule's text as a map `high` pixels high: a stretch of lines a row, as long as they are on average and in the
    colour of what most of them are; and the stretch that is shown, bracketed."""
    kinds, inside = [], False
    for ln in t:
        if ln.startswith("@"):
            inside = True
        kinds.append(kind_of(ln, inside))
    rows, n = "", high // 2
    for k in range(n):
        a, b = k * len(t) // n, max(k * len(t) // n + 1, (k + 1) * len(t) // n)
        part = [kinds[i] for i in range(a, b) if kinds[i]]
        if part:
            w = min(30, 30 * sum(len(t[i]) for i in range(a, b)) / (b - a) / 60)
            rows += f'<rect class="{max(set(part), key=part.count)}" y="{2 * k}" width="{max(w, 2):.1f}" height="1"/>'
    y, h = high * first / len(t), max(high * shown / len(t), 5)
    return f'<svg width="36" height="{high}" viewBox="-3 0 36 {high}">{rows}<path d="M1,{y - .5:.1f}h-4v{h + 1:.1f}h4M29,{y - .5:.1f}h4v{h + 1:.1f}h-4"/></svg>'


def rates():
    """What each frame rate costs the universe it was measured on: asked, shown, generations a second, how much slower."""
    ln = [x[len("ghl-ui: "):].split("\t") for x in open(os.path.join(ROOT, "research", "logs", "2026-12-25", "frame-rate", "page.txt"), encoding="utf-8").read().splitlines() if x.startswith("ghl-ui: rate")]
    loss = {int(x[1]): x[3] for x in ln if x[0] == "rates-stop"}
    return [(int(x[1]), round(float(x[2])), round(float(x[3])), loss[int(x[1])]) for x in ln if x[0] == "rate"]


def rule_names():
    return sorted((f[:-5] for f in os.listdir(os.path.join(ROOT, "research", "golly", "Rules")) if f.endswith(".rule")), key=str.lower)


def polar(c, r, deg):
    return c + r * math.cos(math.radians(deg)), c + r * math.sin(math.radians(deg))


def hue_ring(hue):
    """The hues as a ring of 72 marks about 92, 92, a scale outside it, a needle at `hue` (0 at the top, clockwise)."""
    c, out = 92, ""
    for k in range(72):
        a = -90 + 5 * k
        (x0, y0), (x1, y1), (x2, y2), (x3, y3) = polar(c, 74, a - 2), polar(c, 84, a - 2), polar(c, 84, a + 2), polar(c, 74, a + 2)
        out += f'<path fill="hsl({5 * k} 100% 50%)" d="M{x0:.1f},{y0:.1f}L{x1:.1f},{y1:.1f}L{x2:.1f},{y2:.1f}L{x3:.1f},{y3:.1f}z"/>'
    ticks = "".join("M%.1f,%.1fL%.1f,%.1f" % (polar(c, 87, a) + polar(c, 91 if a % 30 else 93, a)) for a in range(0, 360, 10))
    (x0, y0), (x1, y1) = polar(c, 69, hue - 90), polar(c, 92, hue - 90)
    return (out + f'<path d="{ticks}" fill="none" stroke="var(--k-chrome2)" stroke-opacity=".6"/><path d="M{x0:.1f},{y0:.1f}L{x1:.1f},{y1:.1f}" stroke="#fff" stroke-width="2" style="filter:drop-shadow(0 0 2px #fff)"/>')


def _way(a, b, supply, tail, on, over, off, colour):
    """A way of a selector between its holes `a` and `b`: its tap, its tail, and the blade where it is the one chosen, or where it is asked for."""
    (ax, ay), (bx, by) = a, b
    n = math.dist(a, b)
    ux, uy = (bx - ax) / n * wires.EDGE, (by - ay) / n * wires.EDGE
    hot = colour or "var(--c-hot)"
    wire = hot if on or colour else "var(--k-chrome2)"
    g = wires.hidden(supply + [(ax - ux, ay - uy)], wires.ON, wires.UP, wire) + wires.hidden([(bx + ux, by + uy), tail], wires.UP, wires.DOWN, wire)
    if on:
        g += wires.breaker(ax, ay, bx, by, None, hot)
    elif over and not off:
        g += wires.breaker(ax, ay, bx, by, None, "var(--c-glow)", asked=f"color-mix(in srgb,{hot} 60%,transparent)")
    else:
        g += wires.breaker(ax, ay, bx, by, None, f"color-mix(in srgb,{wire} 90%,transparent)", there=False)
    return f'<g opacity=".5">{g}</g>' if off and not on else g


def selector(options, on, over=None, off=(), pitch=24, colours=None, cls=""):
    """One of a few: `options` words, or (words, what it does); `on` the chosen one, `over` the one under the pointer, `off` those that cannot be chosen now;
    `colours` where a choice is a colour: its wire's. (ui/controls/src/toggle.rs, `Selector`.)"""
    n = len(options)
    bus, a, b, tail, words_x = 4.5, 28.5, 52.5, 72.0, 78
    y = lambda i: pitch * i + pitch / 2 + .5  # noqa: E731
    t = wires.TURN
    g = wires.hidden([(bus, y(on) - t), (bus, y(n - 1) - t)], wires.ON, wires.ON, "var(--k-chrome2)") if on < n - 1 else ""
    for i in range(n):
        supply = ([(bus, 0)] if i == on else []) + [(bus, y(i) - t), (bus + t, y(i))]
        g += _way((a, y(i)), (b, y(i)), supply, (tail, y(i)), i == on, i == over, i in off, colours[i] if colours else None)
    say = lambda o: esc(o) if isinstance(o, str) else f"{esc(o[0])}<small>{esc(o[1])}</small>"  # noqa: E731
    words = "".join(f'<span class="{" ".join(c for c, t in (("is-on", i == on), ("is-over", i == over), ("is-off", i in off)) if t)}">{say(o)}</span>' for i, o in enumerate(options))
    return f'<span class="k-selector {cls}"><svg width="{words_x}" height="{n * pitch}" viewBox="0 0 {words_x} {n * pitch}">{g}</svg><div style="--p:{pitch}px">{words}</div></span>'


def selector_row(options, on, over=None, off=(), wide=64, cls=""):
    """One of a few in an order, with short names: in a row, the supply along the top (`Taps`)."""
    n = len(options)
    x = lambda i: 12 + round(wide * (i + .5)) + .5  # noqa: E731
    bus, a, b, tail = 3.5, 15.5, 31.5, 41.0
    t = wires.TURN
    g = wires.hidden([(x(on) - t, bus), (x(n - 1) - t, bus)], wires.ON, wires.ON, "var(--k-chrome2)") if on < n - 1 else ""
    for i in range(n):
        supply = ([(0, bus)] if i == on else []) + [(x(i) - t, bus), (x(i), bus + t)]
        g += _way((x(i), a), (x(i), b), supply, (x(i), tail), i == on, i == over, i in off, None)
    words = "".join(f'<span style="width:{wide}px" class="{" ".join(c for c, t in (("is-on", i == on), ("is-over", i == over), ("is-off", i in off)) if t)}">{esc(o)}</span>' for i, o in enumerate(options))
    w = 13 + wide * n
    return f'<span class="k-selector is-row {cls}"><svg width="{w}" height="42" viewBox="0 0 {w} 42">{g}</svg><div style="padding-left:12px">{words}</div></span>'


def choices():
    """The visuals' settings that are one of a few, as the program declares them: by their key's ident, (name, what it says, options)."""
    import vis_settings
    out = {}
    for ds in vis_settings.declared().values():
        for d in ds:
            if d.kind == "choice":
                out[d.ident] = (d.name, d.about, d.options)
    return out


def figures(ic, pal, keys):
    """The specimens: (id, name, class, what is said of it, how many of the page's twelve columns it has, its markup). `ic` an
    icon, `pal` Hutton32's colours, `keys` the key table's rows."""
    import controls
    import pieces
    K = {k["action"]: k for k in keys}
    key = lambda a: f'<i class="k-key">{esc(K[a]["key"])}</i>'  # noqa: E731
    menu_of = lambda k: k["group"].split(" (")[0]  # noqa: E731
    caps = lambda t: "".join(f'<span class="k-keycap">{esc(x)}</span>' for x in re.split(r"[ +]", t))  # noqa: E731
    row = lambda inner, cls="": f'<div{f" class={chr(34)}{cls}{chr(34)}" if cls else ""}>{inner}</div>'  # noqa: E731
    out = []
    add = lambda *a: out.append(a)  # noqa: E731

    # ---- the menus and the palette
    view = [k for k in keys if menu_of(k) == "View"]
    stands = {"view.cursor": "is-switch is-closed", "view.follow": "is-switch", "view.recall": "is-off", "view.fit": "is-on"}
    menu = "".join(row(f'{ic(k["icon"])}<span>{esc(k["label"])}{"<small>no view is kept for this pattern</small>" if k["action"] == "view.recall" else ""}</span>'
                       + (key(k["action"]) if k.get("key") else "<i></i>"), stands.get(k["action"], "")) for k in view)
    add("menu", "A menu, opened", ".k-list.is-menu", "It hangs on a bus, every command tapped from it. A switch is a contact in its tap: closed and warm, on; its blade lifted, off. What cannot run now hangs by a dashed wire.", 5,
        f'<div style="display:grid;justify-items:start"><span class="k-menu"><span>Edit</span><span class="is-on">View</span><span>Run</span><span>Overlays</span></span><div class="k-list is-menu" style="width:380px">{menu}</div></div>')

    q = "fra"
    found = sorted(((s[0], i, k, s[1]) for i, k in enumerate(keys) for s in [score(q, k["label"])] if s), key=lambda t: t[:2])
    rows = "".join(row(f'{ic(k["icon"])}<span>{lit(k["label"], at)}</span><i class="k-tag">{menu_of(k)}</i>{key(k["action"]) if k.get("key") else "<i></i>"}', "is-on" if n == 0 else "") for n, (_, _, k, at) in enumerate(found[:8]))
    field = lambda text, k2: (f'<span class="k-input is-over" style="width:{{w}}px;gap:10px">{ic("search")}<span>{text}<i class="k-caret"></i></span>{k2}</span>')  # noqa: E731
    foot = lambda n, say: f'<footer><span>{n}</span><span><i class="k-key">↑ ↓</i> choose</span><span><i class="k-key">Enter</i> {say}</span><span><i class="k-key">Esc</i> close</span></footer>'  # noqa: E731
    add("palette", "The palette, opened", ".k-list.is-palette", f"Typed into its field in the top strip; the matches drop from it on the same bus, the letters found in teal, each with its menu. {len(found)} of {len(keys)} commands hold these letters.", 7,
        f'<div style="display:grid;gap:0;justify-items:start">{field(esc(q), key("keys.palette")).format(w=236)}<div class="k-list is-palette" style="width:580px">{rows}{foot(f"{len(found)} of {len(keys)} commands", "run it")}</div></div>')

    misc = os.path.join(ROOT, "research", "hutton32-computer", "misc")
    files = [f for f in sorted(os.listdir(misc), key=str.lower) if f.lower().startswith("s") and (os.path.isdir(os.path.join(misc, f)) or f.endswith((".rle", ".mc")))]
    path = "".join(row(f'{ic("file")}<span class="k-file">{esc(f)}</span><i></i><i class="k-tag">{os.path.getsize(os.path.join(misc, f)) // 1024 + 1:,} KB</i>', "is-on" if i == len(files) - 1 else "") for i, f in enumerate(files))
    add("palette-value", "The palette, asking for a value", ".k-list>header", "A command that needs a value asks for it in the same place: what it takes at the head, and what fits as it is typed.", 7,
        f'<div style="display:grid;justify-items:start">{field("<span class=k-file>hutton32-computer" + chr(92) + "misc" + chr(92) + "s</span>", "").format(w=380)}<div class="k-list is-palette" style="width:580px">'
        f'<header><b>Open a pattern</b><span>a path, completed from the disk; Ctrl+O again for Windows’ dialog</span></header>{path}{foot(f"{len(files)} files", "open it")}</div></div>')

    loops = [n for n in rule_names() if "loop" in n.lower()]
    hit = lambda n: lit(n, set(range(n.lower().index("loop"), n.lower().index("loop") + 4)))  # noqa: E731
    add("combo", "One of many, by typing", ".k-combo", "A select whose list is long: pressed, its field takes letters and its list keeps the names that hold them.", 5,
        f'<div style="display:grid;gap:16px"><span class="k-select" style="width:240px"><span>Hutton32b</span><small>3/{len(rule_names()) + 5}</small>{ic("chevron-down")}</span>'
        f'<div class="k-combo"><div class="k-input k-focus" style="width:240px"><span>loop<i class="k-caret"></i></span><small>{len(loops)} left</small></div>'
        f'<div class="k-list" style="width:240px">' + "".join(row(f'<span>{hit(n)}</span>', "is-on" if i == 0 else "") for i, n in enumerate(loops)) + "</div></div></div>")

    # ---- fields
    glider = "#N Glider\nx = 3, y = 3, rule = B3/S23\nbob$2bo$3o!"
    add("typing", "A field being typed into", ".k-input .is-sel", "The caret stands anywhere in the words; what is selected is on the focus’s colour; what is wrong with them is said under them.", 6,
        f'<div style="display:grid;gap:14px;width:380px"><div class="k-input k-focus is-mono"><span>32x32 movie/<span class="is-sel">32x32</span><i class="k-caret"></i> movie.mc</span></div>'
        f'<div><div class="k-input is-mono is-wrong"><span>16x16 movi/16x16 movie.mc</span></div><div class="k-why">{ic("triangle-exclamation-point")}no such file in the library’s folders</div></div>'
        '<div class="k-input is-off"><span data-hint="the pattern’s tick, or 64 generations a second"></span></div></div>')
    add("area", "Words of more than a line", ".k-area", "The same field, as high as its lines, on a ruler: a pattern typed or pasted as text.", 6,
        f'<div class="k-area k-focus" style="width:380px">{esc(glider)}<i class="k-caret"></i></div>')
    t = rule_text()
    last = max(i for i, ln in enumerate(t) if ln.startswith("var "))
    lines = range(last - 1, last + 10)
    code = "".join(f'<div><b>{i + 1}</b><code class="{kind_of(t[i], True)}">{esc(t[i]) or "&nbsp;"}</code></div>' for i in lines)
    add("code", "Words as they were written", ".k-code", f"Lines on a ruler, each in the colour of what it is; at the right all {len(t):,} of them as a map, and on it the stretch that is shown: a rule’s text.", 6,
        f'<div class="k-code" style="width:460px"><div>{code}</div>{rule_map(t, last - 1, len(lines), 15 * len(lines))}</div>')

    # ---- tables
    trs = "".join(f'<tr{" class=is-on" if a == 240 else ""}><td class="is-num">{"no cap" if a == 2000 else f"{a:,}"}</td><td class="is-num">{shown:,}</td><td class="is-num">{gens:,}</td><td class="is-num{" is-dim" if loss == "0 %" else ""}">{loss}</td>'
                  f'<td><i class="k-meter" style="--v:{loss.replace(" ", "")}{";--e:var(--c-hot)" if a == 240 else ""}"></i></td></tr>' for a, shown, gens, loss in rates())
    add("table", "A table", ".k-table", "Its heads on a ruler, a share in marks beside its number: what each frame rate cost squares.rle, as it was measured.", 6,
        f'<table class="k-table"><tr><th class="is-num">asked</th><th class="is-num">shown</th><th class="is-num">generations a second</th><th class="is-num">slower</th><th></th></tr>{trs}</table>')
    pick = ["run.play", "run.step", "view.cursor", "view.follow", "overlay.tiles", "vis.hold", "own.window"]
    body = ""
    for a in pick:
        k = K[a]
        mod, cls = a == "view.follow", {"view.follow": "is-mod", "view.cursor": "is-on"}.get(a, "")
        cap = '<span class="k-keycap is-mod">G</span>' if mod else caps(k["key"])
        body += (f'<tr{f" class={cls}" if cls else ""}><td>{ic(k["icon"])}{esc(k["label"])}</td><td>{cap}</td><td class="is-dim">{esc(k["where"])}</td>'
                 f'<td>{"<span class=k-reset>W as shipped <span class=" + chr(34) + "k-btn k-small" + chr(34) + ">Put back</span></span>" if mod else ""}</td></tr>')
    add("data", "A table a person works", ".k-table.is-data, .k-keycap", "Sorted by the head that is pressed; the row in hand bracketed, a changed one marked warm: here the keys themselves, drawn as their caps.", 7,
        f'<div style="display:grid;gap:10px"><div style="display:flex;gap:8px"><div class="k-input" style="width:250px">{ic("list-filter")}<span data-hint="Find a key or a command"></span></div>'
        f'<span class="k-select" style="min-width:128px"><span>everywhere</span><small>1/5</small>{ic("chevron-down")}</span></div>'
        f'<table class="k-table is-data" style="width:600px"><tr><th class="is-on">command{ic("chevron-down")}</th><th>key</th><th>where</th><th></th></tr>{body}</table></div>')

    # ---- instruments
    facts = "".join(f'<h6 class="k-tag" style="margin-bottom:0">{g}</h6>' + "".join(f"<div><span>{esc(n)}</span><i></i><b>{up(v)}</b></div>" for n, v in rs) for g, rs in READINGS)
    add("facts", "Readings", ".k-facts", "A name, a row of points, what it is now: the Engines panel made larger, here after four seconds of squares.rle.", 5,
        f'<div class="k-facts" style="width:360px">{facts}</div>'
        f'<div style="display:flex;gap:8px;flex-basis:100%"><span class="k-btn k-small">{ic("flag")}Race now {key("probe.race")}</span><span class="k-btn k-small">{ic("copy")}Copy {key("probe.copy")}</span></div>')
    took = lambda ms: f'<i class="k-meter" style="--v:{100 * (math.log10(ms) + 1) / 3:.0f}%"></i><b>{ms:.2f} ms</b>' if ms else "<i></i><b></b>"  # noqa: E731
    logs = "".join(f'<div style="--e:var({KIND_INK[k]})"><b>{t_:.3f} s</b><i>{esc("flight" if "flight" in k else k)}</i><span>{up(w)}</span>{took(ms)}</div>' for t_, k, w, ms in RECORDS)
    kinds = "".join(f'<span class="k-pick{" is-on" if on else ""}"><i class="k-check{" is-on" if on else ""}"></i>{esc(n)}</span>' for n, on in LOG_KINDS)
    add("log", "Records, and which kinds of them", ".k-log, .k-pick, .k-check", "On a wire, a junction each in the colour of its kind; what it took in marks, ten times as long a third further. Over it a cell a kind, lit where it is shown.", 7,
        f'<div style="display:grid;gap:13px;width:620px"><div class="k-picks">{kinds}</div><div class="k-log">{logs}<i class="k-scroll" style="top:62%;height:38%;right:0"></i></div></div>')
    hexa = pieces.hexa
    means = lambda act, name, parts, now, e: (f'<div style="--e:var({e})">{hexa(K[act]["icon"])}<b>{name}</b><ul>' + "".join(f"<li>{x}</li>" for x in parts) + f"</ul><small>{now}</small></div>")  # noqa: E731
    add("legend", "What the colours mean", ".k-legend, .k-hex", "The overlay’s lamp made larger, in its cell; its name; what each of its marks stands for, a tap a part; and what the engine says of it at this generation.", 5,
        '<div class="k-legend" style="width:400px">'
        + means("overlay.tiles", "Tiles and strips", ("a tile of 64 × 64 cells; stronger, stepped by the last generation", "a strip of its four rows, filled where it was stepped", "a bar at a strip that came out changed", "a dot on a tile the next generation steps"),
                "72 tiles in view; the last generation stepped 46 of them (584 strips)", "--c-eng-tiles")
        + means("overlay.changed", "Changed cells", ("each cell whose state differs from the frame before",), "compared on the GPU, from the two frames it has", "--c-glow") + "</div>")

    # ---- what stands over everything
    total = sum(m for *_, m in SAVER)
    entries = "".join(f'<tr{" class=is-on" if i == 1 else ""}><td class="is-num is-dim">{i + 1}</td><td><span class="k-file"{" style=color:var(--c-ink)" if i == 1 else ""}>{esc(p)}</span></td><td>{esc(s)}</td><td class="is-num">{m} min</td></tr>' for i, (p, s, m) in enumerate(SAVER))
    lanes = "".join(f'<i style="--n:{m}"{" class=is-on" if i == 1 else ""}>{i + 1}</i>' for i, (_, _, m) in enumerate(SAVER))
    holds = ((ic("file") + "a file of the library", f'<span class="k-file">{esc(SAVER[1][0])}</span>', "max"), (ic("file") + "one that is not there", '<span class="k-file" style="color:var(--c-warn)">no such file.rle</span>', "4,096"),
             (ic("file") + "words that say nothing", f'<span class="k-file">{esc(SAVER[3][0])}</span>', '<span style="color:var(--c-warn)">fast</span>'))
    add("cells", "What a cell of a table holds", ".k-table.is-data .k-file", "A file is written as files are, in the colour of what is there; one that is not, and words that cannot be taken, in the colour of what is wrong.", 5,
        '<table class="k-table is-data" style="width:480px"><tr><th></th><th>pattern</th><th>speed</th></tr>' + "".join(f"<tr><td class=is-dim>{a}</td><td>{b}</td><td>{c}</td></tr>" for a, b, c in holds) + "</table>")
    add("dialog", "A window that stands alone", ".k-dialog, .k-lanes", "Its corners framed, a ruler under its head: here the screensaver’s settings as Windows asks for them, the round it plays drawn as long as its parts last.", 7,
        f'<div class="k-dialog" style="width:620px"><header><p class="k-head">{ic("monitor-play")}Screensaver</p><span class="k-badge">{len(SAVER)} entries</span><span class="k-badge">{total} min a round</span><span class="k-ctl"><i>{ic("x")}</i></span></header>'
        f'<div style="display:grid;gap:14px"><div class="k-lanes">{lanes}</div><table class="k-table is-data" style="width:100%"><tr><th class="is-num" style="width:16px"></th><th>pattern</th><th>speed</th><th class="is-num">plays for</th></tr>{entries}</table>'
        '<div style="display:flex;align-items:center;gap:11px"><span class="k-switch"></span><span class="k-body">Shuffle: the entries play in an order of chance</span></div></div>'
        '<footer><span class="k-body">When Windows starts it, and after how long, stays in its own settings.</span><span class="k-btn is-main">OK</span><span class="k-btn">Cancel</span></footer></div>')
    has, wants = K["view.cursor"]["label"], K["view.follow"]["label"]
    asked = pieces.key_wanted("C is taken in the viewport", "C", has, wants, ("Change over", "Swap the two", "Leave it"),
                              ((0, "Changed over, "), (1, has), (0, " has no key. Swapped, it has "), (1, K["view.follow"]["key"]), (0, ".")))
    add("ask", "A question that cannot wait", ".k-ask, .k-over", "Striped as a warning is, its mark in a cell; what is asked, what comes of yes, an answer a button. Two that want one key are drawn as what they are: a change-over switch, the way it can be thrown dashed, and under the answers what comes of each.", 6,
        f'<div style="display:grid;gap:18px;width:470px"><div class="k-ask is-warn" style="width:410px">{hexa("rotate-ccw")}<b>Put every setting back?</b><p><b>7 settings</b> go to what the program ships. Until the window is closed, Cancel takes this back too.</p>'
        '<span><span class="k-btn is-warn">Put all of them back</span><span class="k-btn is-quiet">Keep them</span></span></div>'
        f'{asked}</div>')
    add("toast", "The message row", ".k-toast", "Let down from the strip while there is something to say: a word of the program’s, work in flight, a refusal in its three parts.", 6,
        f'<div style="display:grid;gap:16px;width:520px"><div class="k-drop"><div class="k-toast"><span class="k-tag">{ic("bookmark-plus")}kept</span><span>View 2; ’ 2 comes back to it.</span></div></div>'
        f'<div class="k-toast is-work"><span class="k-tag"><i class="k-spin"></i>reading</span><span>metapixel-galaxy.mc.gz <small>12,288 of 33,554 KB</small></span><span class="k-percent">37 %</span><div class="k-prog" style="--v:37%"><i><i></i></i></div></div>'
        f'<div class="k-toast is-warn"><span class="k-tag">{ic("triangle-exclamation-point")}not opened</span><span><b>counter.rle, line 14:</b> state 33, and Hutton32b has 32. <small>The universe on screen is unchanged.</small></span><i class="k-key">Esc</i></div></div>')
    c9 = pal[9]
    violet, teal = "#8F7BFF", "#45E6D6"
    MEANINGS, PLATE = meanings()
    d, nearest, by = min((math.dist(pieces.oklab(violet), pieces.oklab(c)), n, c) for n, c in MEANINGS)
    held = ((None, "words", f"{pieces.contrast(violet, PLATE):.1f} to 1", ", of 4.5 at the least", False), (by, f"nearest: {nearest}", f"{d:.2f}", ", of 0.10 at the least", False))
    add("colour", "A colour", ".k-colour, .k-colours, .k-least", "Its cell and how it is written; pressed, the hues as a ring with a needle, as the dial is, the plane of the one chosen inside it, its three parts on scales, the shipped one beside it. Of one that is to be read and to mean one thing it says how it stands: under the dashed line words in it cannot be read, and at the hues marked outside the ring it could be taken for another.", 7,
        f'<div style="display:flex;gap:26px;align-items:flex-start;flex-wrap:wrap"><div style="display:grid;gap:7px;justify-items:start"><span style="display:flex;gap:10px;align-items:center"><span class="k-colour is-over" style="--st:{c9}"><i></i>{c9.upper()}</span><span class="k-body">state 9</span></span>'
        f'{pieces.picker(c9, "#8a8aff", "9")}</div><div style="display:grid;gap:7px;justify-items:start"><span style="display:flex;gap:10px;align-items:center"><span class="k-colour is-over" style="--st:{violet}"><i></i>{violet}</span><span class="k-body">the accent</span></span>'
        f'{pieces.picker(violet, teal, "", MEANINGS, PLATE, (4.5, .10), held)}</div></div>')
    add("minis", "Arrangements", ".k-minis, .k-mini", "Each as a small window, its panels where they stand with their pictures, a visual in the holo blue; its name and what it holds. The one in hand has the corners of a target; what is on screen now says so; the last place is for one more.", 8,
        pieces.arrangements(json.load(open(os.path.join(ROOT, "ui", "data", "own.json"), encoding="utf-8"))["arrangements"]))
    add("bind", "A key to bind", ".k-bind", "The caps of the key an action has; pressed, it waits for another between the marks of a target; one that is taken here is shown with what has it.", 6,
        f'<div style="display:grid;grid-template-columns:auto 1fr;gap:11px 18px;align-items:center"><span class="k-bind">{caps("Shift+I")}</span><span class="k-body">at rest</span>'
        '<span class="k-bind is-waiting">press a key<i class="k-caret" style="margin-left:6px"></i></span><span class="k-body">waiting: Esc leaves it as it was, Delete takes it away</span>'
        f'<span class="k-bind is-waiting">{caps("F")}<span style="margin-left:7px">then a key</span><i class="k-caret" style="margin-left:6px"></i></span><span class="k-body">the first key of a group’s pressed: its second is waited for</span>'
        '<span class="k-bind"><span class="k-keycap is-mod">G</span></span><span class="k-reset" style="justify-content:flex-start">W as shipped <span class="k-btn k-small">Put back</span></span>'
        f'<span class="k-bind"><span class="k-keycap is-wrong">C</span></span><span class="k-why" style="margin:0">{ic("triangle-exclamation-point")}Cell cursor on or off has it here</span></div>')

    # ---- small things
    about = "GPU kernels compiling: the rule’s programs for the graphics card are being built, up to a minute the first time a rule is seen; the universe plays on the processor meanwhile."
    led = lambda inner: f'<div class="k-led"><svg width="30" height="40"><circle cx="6" cy="6" r="3.5"/><path d="M8.5,8.5L17,17V28H30"/></svg>{inner}</div>'  # noqa: E731
    add("tip", "Tips", ".k-tip, .k-led", "What a thing is, led from the thing under the pointer: its name and its key; why it cannot be used now; words of more than a line.", 6,
        f'<div style="display:grid;gap:10px;justify-items:start">{led(f"""<div class="k-tip"><b><span>{esc(K["probe.race"]["label"])}</span>{key("probe.race")}</b></div>""")}'
        f'{led(f"""<div class="k-tip is-long"><b><span>{esc(K["view.recall"]["label"])}</span>{key("view.recall")}</b><span class="is-why">no view is kept for this pattern</span></div>""")}'
        f'{led(f"""<div class="k-tip is-long"><b>In the background</b><span>{about}</span></div>""")}</div>')
    tools = [("run.rewind", "FA", ""), ("run.play", "FS", ""), ("run.step", "FD", ""), ("run.slower", "FF", ""), ("run.faster", "FG", ""), ("run.max", "FH", " is-on")]
    flag = lambda h, y=-15: f'<i class="k-stem" style="left:-3px;top:{y}px;height:19px"></i><i class="k-hint" style="left:-3px;top:{y}px"><b>{h[0]}</b>{h[1]}</i>'  # noqa: E731
    add("hint", "Hint letters", ".k-hint", "H plants a flag on every control in view; typing its letters does what a press would. F is typed here, and warm. Where another control stands right over it, in a list or the honeycomb, a control has its flag on itself.", 6,
        '<div style="display:grid;gap:16px"><div style="display:flex;gap:14px;align-items:center;padding-top:16px">' + "".join(f'<span style="position:relative;display:inline-flex"><span class="k-tool{on}">{ic(K[a]["icon"])}</span>{flag(h)}</span>' for a, h, on in tools)
        + f'<span style="position:relative;display:inline-flex"><span class="k-btn k-small">Put back</span>{flag("FJ")}</span></div>'
        + f'<div class="k-tree" style="width:210px">' + "".join(f'<div class="is-bare" style="--d:0"><i></i><span class="k-file">{n}</span><b style="position:absolute;inset:0">{flag(h, -3)}</b></div>' for n, h in (("fractal.rle", "FK"), ("ruletable tests.mc", "FL"), ("squares.rle", "FA"))) + "</div></div>")
    names = ("gauge", "activity", "cpu", "crosshair-2-dot", "layers", "logs")    # (as a small window has them)
    # an island of pointy-topped cells 22 across round the tag's three cells and the lamps, as the console's are
    n, dx = 3 + len(names), 22
    top_ = "".join(f"L{dx * k + 11},{2}L{dx * (k + 1)},{8}" for k in range(n))
    foot_ = "".join(f"L{dx * k - 11},{34}L{dx * (k - 1)},{28}" for k in range(n, 0, -1))
    isl = f'<svg width="{dx * n}" height="36" viewBox="0 0 {dx * n} 36"><path d="M0,8{top_}V28{foot_}z"/></svg>'
    add("shelf", "The panels that are closed", ".k-shelf", "Each panel has its lamp in the console, in the honeycomb’s island Panels. Only while the console is closed too do the closed ones stand here, an island of their own, a cell a panel, muted, for they are off; a press opens one where it was.", 6,
        f'<span class="k-shelf" style="width:{dx * n}px">{isl}<span class="k-tag" style="left:12px;top:8px">closed</span>' + "".join(f'<span{" class=is-over" if i == 2 else ""} style="left:{dx * (3 + i) + 1}px;top:8px">{ic(nm)}</span>' for i, nm in enumerate(names)) + "</span>")
    win = '<svg class="is-win" width="138" height="32" viewBox="0 0 138 32"><path d="M18,16.5h10M64.5,11.5h10v10h-10zM110.5,11.5l10,10M120.5,11.5l-10,10"/></svg>'
    add("titlebar", "A panel in a window of its own", ".k-titlebar", "Its head, in place of Windows’ own: the icon and the name, the way back onto the board, Windows’ three buttons.", 6,
        f'<div style="width:480px"><div class="k-titlebar">{ic("library")}<b>Patterns</b><span class="k-ctl"><i>{ic("external-link")}</i></span>{win}</div><div class="k-plate k-s2" style="height:34px"></div></div>')
    add("range", "An amount in its range", ".k-range, .k-slider, .k-number", "The dial’s scale unrolled: the band up to the value, a needle across it, a mark where the program ships it, the ends, and the figure as a readout.", 6,
        '<div style="display:grid;gap:14px;width:420px"><div style="display:flex;align-items:center;gap:16px"><span class="k-range"><span class="k-slider is-mod" style="--v:50%;--s:62.5%"><i></i><b></b><u></u></span><span><small>80</small><small>400</small></span></span>'
        '<span class="k-number is-mod"><b>240</b><small>nits</small><i></i></span></div>'
        '<div style="display:flex;align-items:center;gap:16px"><span class="k-range"><span class="k-slider" style="--v:16.7%;--s:16.7%"><i></i><b></b><u></u></span><span><small>100</small><small>1,000</small></span></span>'
        '<span class="k-number"><b>250</b><small>nits</small><i></i></span></div></div>')
    add("comb", "The states of a rule", ".k-comb, .k-chip", "A cell of the honeycomb a state, in its own colour: full where it glows as a cell changes into it, its outline alone where it does not. Where one is chosen of them, the one in hand has the corners of a target, and one whose colour is a person’s own the mark of what is changed. Hutton32’s thirty-two.", 6,
        '<div style="display:grid;gap:18px">' + controls.comb(pal, set(range(32)) - {0, 13, 14, 15, 16}, (0,)) + controls.comb(pal[:9] + ["#2E6BFF"] + pal[10:], range(32), (0,), hand=9, changed=(9,)) + "</div>")

    # ---- every control in every state
    states = ("at rest", "pointer over", "pressed", "keyboard’s focus", "changed", "cannot now")
    cls = ("", "is-over", "is-down", "k-focus", "is-mod", "is-off")
    dash = '<span class="k-dim">–</span>'
    every, _ = pictos.lamps()
    fam, mask = next((o[3], o[4]) for o in every if o[1] == "overlay.tiles")
    lamp = lambda c: f'<i class="k-lamp is-{fam} {"is-disabled" if c == "is-off" else c}" style="margin:3px 0;--p:{mask}"></i>'  # noqa: E731

    def line(name, make, without=()):
        return f'<tr><td class="is-dim">{name}</td>' + "".join(f"<td>{dash if i in without else make(c)}</td>" for i, c in enumerate(cls)) + "</tr>"
    grid = "".join((
        line("button", lambda c: f'<span class="k-btn {c}">Test card</span>', (4,)),
        line("the one asked for", lambda c: f'<span class="k-btn is-main {c}">OK</span>', (4, 5)),
        line("tool", lambda c: f'<span class="k-tool {c}">{ic("scan")}</span>', (4,)),
        line("tool that is on", lambda c: f'<span class="k-tool is-on {c}">{ic("lightbulb")}</span>', (4, 5)),
        line("field", lambda c: f'<span class="k-input {c}" style="width:112px"><span{" style=color:var(--c-hot)" if c == "is-mod" else ""}>4,096</span></span>', (2,)),
        line("select", lambda c: f'<span class="k-select {c}" style="min-width:118px"><span>by kind</span><small>1/3</small>{ic("chevron-down")}</span>', (2,)),
        line("figure", lambda c: f'<span class="k-number {c}"><b>250</b><small>nits</small><i></i></span>', (2,)),
        line("switch, on", lambda c: f'<span class="k-switch is-on {c}"></span>', (2, 4)),
        line("switch, off", lambda c: f'<span class="k-switch {c}"></span>', (2, 4)),
        line("menu", lambda c: f'<span class="k-menu"><span class="{c}">Overlays</span></span>', (2, 3, 4, 5)),
        line("cell with its words", lambda c: f'<span class="k-pick {"is-on" if c in ("", "k-focus") else ""} {c}"><i class="k-check{" is-on" if c in ("", "k-focus") else ""}"></i>races</span>', (2, 4)),
        line("cell that is on", lambda c: f'<span class="k-pick is-on {c}"><i class="k-check is-on"></i>races</span>', (2, 4)),
        line("slider", lambda c: f'<span class="k-slider {c}" style="display:block;width:122px;--v:40%"><i></i><b></b></span>'),
        line("scroll bar", lambda c: f'<span style="position:relative;display:block;width:60px;height:26px"><i class="k-scroll {"is-over" if c in ("is-over", "is-down") else ""}" style="top:4px;height:18px;left:0"></i></span>', (3, 4, 5)),
        line("choice", lambda c: f'<span class="k-seg {"is-off" if c == "is-off" else ""}"><span class="is-on">All</span><span class="{"" if c == "is-off" else c}">Changed</span></span>', (2, 3, 4)),
        line("numbered tile", lambda c: f'<span class="k-tile k-small {c}">3</span>', (4, 5)),
        line("tile in use", lambda c: f'<span class="k-tile k-small is-on {c}">3</span>', (4, 5)),
        line("tile of nothing", lambda c: f'<span class="k-tile k-small is-off {c}">7</span>', (4, 5)),
        line("lamp", lambda c: lamp(c), (2, 3, 4)),
        line("lamp that is on", lambda c: lamp("is-on " + c), (2, 3, 4, 5)),
        line("a state", lambda c: f'<span class="k-chip {"" if c == "is-off" else "is-on"} {c}" style="--st:{pal[9]};--ink:#fff"><b>9</b></span>', (2, 4)),
    ))
    add("states", "Every control, in every state", ".is-over, .is-down, .k-focus, .is-mod, .is-off", "One rule for all of them. (Rest the pointer on any control of this page: it answers as the program’s will.)", 12,
        '<table class="k-table"><tr><th></th>' + "".join(f"<th>{s}</th>" for s in states) + f"</tr>{grid}</table>")

    # ---- one of a few
    ch = choices()
    meet = ("When two panels meet", "", ("Both stay, the last handled in front", "The one handled longer ago gives way"))
    pages = open(os.path.join(ROOT, "ui", "src", "app", "pages.rs"), encoding="utf-8").read()
    assert all(f'"{w}"' in pages for w in meet[2]), "the choices of ui/src/app/pages.rs have other words now"
    titled = lambda c, inner, w="": f'<div style="{w}"><h6 class="k-tag" style="margin:0 0 9px">{esc(c[0])}</h6>{inner}</div>'  # noqa: E731
    cols = {"warm": "var(--c-hot)", "white": "var(--c-ink)", "teal": "var(--c-cool2)", "blue": "var(--c-holo2)"}
    rate = ch["RATE"]
    short = [re.sub(r"(?: times)? a second$", "", o).replace("twice", "2").replace("once", "1") for o in rate[2]]
    add("selector", "One of a few, all in sight", ".k-selector, .k-selector.is-row", "One wire in place of radio buttons, and as many pairs of holes in the page: it is plugged into one of them. The supply comes under the page, lit as far as the one chosen. "
        "Under the pointer, where the wire would go; what cannot be chosen now is at half its strength. Choices in an order stand in a row, the supply along their top. A choice that is a colour has its wire in it.", 12,
        '<div style="display:grid;grid-template-columns:auto auto auto;gap:34px 60px;justify-content:start;align-items:start">'
        + titled(ch["GLOW"], selector(ch["GLOW"][2], 0, over=2)) + titled(meet, selector(meet[2], 0)) + titled(ch["GATES"], selector(ch["GATES"][2], 2, colours=[cols[c] for c in ch["GATES"][2]]))
        + titled(ch["DETAIL"], selector(ch["DETAIL"][2], 1, off=(3,))) + titled((rate[0] + ", a second",), selector_row(short, 0, over=2)) + titled(meet, selector(meet[2], 1, cls="k-focus")) + "</div>")
    add("wires", "What hangs on a switch", ".k-switch, [data-needs]", "A setting that needs another is wired to it under the page: the wire leaves the switch by its second hole and comes up at what hangs on it. "
        "While it is on, light runs along it, out of that hole and down the others; off, the wire is cold and what hangs on it waits at 40 %.", 12,
        '<div style="display:grid;grid-template-columns:1fr 1fr;gap:0 44px;width:100%">' + "".join(hanging(ic, on) for on in (True, False)) + "</div>")
    return out


def hanging(ic, on):
    """The rows of the settings' page of light that hang on its first one, with it on or off (ui/src/app/pages.rs)."""
    off, why = ("", "") if on else (" is-off", " (HDR output is off)")
    row = lambda icon, name, about, ctl, needs="": (f'<div class="k-set" style="--ctl-w:215px;--back-w:0px" data-name="{name}"{needs}><div>{ic(icon)}<b>{name}</b><span>{about}</span></div><div>{ctl}</div><div></div></div>')  # noqa: E731
    need = ' data-needs="HDR output"'
    switch = lambda is_on, cls="": f'<span class="k-switch{" is-on" if is_on else ""}{cls}"></span><span class="k-body{cls}">{"on" if is_on else "off"}</span>'  # noqa: E731
    slide = lambda at, n: f'<span class="k-slider{off}" style="--v:{at}%"><i></i><b></b></span><span class="k-number{off}"><b>{n}</b><small>nits</small><i></i></span>'  # noqa: E731
    return ("<div data-wires>" + row("sun", "HDR output", "Which swapchain the window has; nothing at or under paper white changes appearance", switch(on))
            + row("sunrise", "Paper white", "Everything that is not lit, together" + why, slide(62.5, 280), need) + row("arrow-up-to-line", "Peak", "The ceiling of every lit thing" + why, slide(100, "1000"), need)
            + row("lightbulb", "Light what changed", "A cell glows five times as bright in the frame it changed" + why, switch(True, off), need) + "</div>")


PAGE_CSS = """
.rest{display:grid;grid-template-columns:repeat(12,minmax(0,1fr));gap:26px 20px;margin-top:18px}
.rest>figure{margin:0;display:grid;grid-template-rows:auto 1fr;gap:8px} .rest figcaption{display:grid;grid-template-columns:auto 1fr;gap:0 10px;align-items:baseline;align-content:start}
.rest figcaption>b{font:400 20px/1 var(--c-num);color:var(--c-hot)} .rest figcaption>strong{font:600 17px/1.1 var(--c-font);color:var(--c-ink)} .rest figcaption>strong>code{margin-left:8px}
.rest figcaption>span{grid-column:2;font:500 13px/1.35 var(--c-font);color:var(--c-ink2);margin-top:3px}
.rest .spec{padding:22px 22px;align-content:flex-start} .rest .k-table{width:auto;margin:0;font-size:var(--k-t-body)} .rest .k-table :is(th,td){border:0;vertical-align:middle} .rest .k-table th{vertical-align:bottom} .rest .k-table[style*="100%"]{width:100%}
.rest .k-table td{height:30px} .rest #r-table td,.rest #r-dialog td{height:24px} .rest #r-states td{height:36px} .rest .k-ask>p,.rest .k-list>header,.rest .k-dialog .k-head{max-width:none}
"""


def page(ic, pal, keys, numbers):
    """The section of the kit's page."""
    figs = figures(ic, pal, keys)
    cells = "".join(f'<figure id="r-{i}" style="grid-column:span {w}"><figcaption><b>{n}</b><strong>{name}<code>{esc(cls)}</code></strong><span>{esc(what)}</span></figcaption>'
                    f'<div class="spec k-ground k-glow">{numbers(inner)}</div></figure>' for n, (i, name, cls, what, w, inner) in enumerate(figs, 1))
    return (f'<section class="kc" id="controls-rest"><h3>Controls, the rest</h3>\n<p>What the kit lacked for the program to be made of it alone: {len(figs)} pieces, each with its number, in the language of '
            "the instruments: buses and contacts, scales and needles, the cells of the honeycomb. The commands, the keys, the names and the figures are the program’s own.</p>\n"
            f'<div class="rest">{cells}</div></section>')


def keys_of(spec):
    reg = json.loads(re.search(r'<script type="application/json" id="spec-registry">(.*?)</script>', open(spec, encoding="utf-8").read(), flags=re.S).group(1))
    import icons
    icon = {k["action"]: k["icon"] for k in icons.keys()}
    return [dict(k, icon=icon[k["action"]]) for k in reg["keys"]]
