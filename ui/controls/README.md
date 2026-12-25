# controls

The controls of GHL's interface, as its kit draws them: [`ui/kit/index.html`](../kit/index.html), the pages *Controls* and
*Controls, the rest*. They are built on egui, which has the layers, the pointer, the text and what a reader of the screen is
told; nothing of egui's own looks is used.

## How a control is used

```rust
let r = Button::new("Race the engines now", "Race now").icon("flag").key(Some("X")).small().at(ui, icons, at);
if r.clicked() {
  // ...
}
let t = Field::new("Find a rule by its name", &words).icon("list-filter").large().stand(Stand::default().focus(true)).show(ui, icons, place);
if let Some(at) = t.at {
  at.to(&mut words); // the pointer put the caret somewhere
}
```

- Its first argument is its name: what it does, for a reader of the screen and for the letters that name controls.
- It is given its state and hands back what was done to it. The value, the focus and whether a list is open are the program's;
  the control changes nothing in place. It reads no keys: the program turns them into the same values.
- `Stand` says how it stands: it has the focus, its value is not the one shipped, or it cannot be used now, and why.
- It is drawn where it is told, and says how large it is before that (`size`, `high`).
- It draws in one colour a mark. A drawing mixes a colour at a strength with the plate under it on sRGB values, and a window in
  HDR blends in linear light: so `draw::stand_on` says which plate the controls stand on, each colour is mixed with it once
  (`Pen::mix`), and the result is laid down opaque. Where what lies under a mark is to show through (a box over the cells, the
  light round lit things) `Pen::veil` gives the half-transparent colour that comes out the drawing's mix;
  `draw::blends_in_linear` says which way the target blends.
- A program that uses the crate asks egui for no press of its own. What a person can press in it is a control, or one of the ten
  parts of a window that `Instrument` names: `ui/tests/lint.rs` holds that, and that each of the ten is drawn in the
  specification.

## What there is

| Module | Controls | In the kit |
|---|---|---|
| `button` | `Button`, `Tool`, `Tile`, `Ctl`, `Grip` | `.k-btn`, `.k-tool`, `.k-tile`, `.k-ctl`, `.k-grip` |
| `toggle` | `Switch`, `Check`, `Seg`, `Selector`, `Taps`, `change_over` | `.k-switch`, `.k-check`, `.k-seg`, `.k-selector`, `.k-over` |
| `amount` | `Slider`, `Number`, `meter`, `progress` | `.k-slider`, `.k-number`, `.k-meter`, `.k-prog` |
| `rate` | `Rate`: an amount on a scale of equal ratios, its post held by the `Rung`s it comes by | `.k-rate` |
| `field`, `edit` | `Field`, `Area`, and the text typed: `Edit` (caret, selection, undo) | `.k-input`, `.k-area` |
| `list` | `List`, `Select`, `menu_title` | `.k-list`, `.k-select`, `.k-menu` |
| `keycap`, `keyboard` | `Keycap`, `Bind`, `Keyboard` | `.k-keycap`, `.k-bind`, `.k-kb` |
| `tree`, `scroll` | `Node` with `wires`, `Scroll` | `.k-tree`, `.k-scroll` |
| `page` | `SettingRow`, `Fold`, `Tabs`, `Note`, `Badge`, `crumbs`, `empty`; `working` and `doing`, what is on its way, with a spinner | `.k-set`, `.k-fold`, `.k-tabs`, `.k-note`, `.k-badge`, `.k-crumbs`, `.k-empty`, `.k-spin` |
| `table` | `Table`, `fact`, `Record`, `Code`, `lanes`, `well` | `.k-table`, `.k-facts`, `.k-log`, `.k-code`, `.k-lanes` |
| `comb` | `Comb`, `Meaning`, `Shelf` | `.k-comb`, `.k-legend`, `.k-shelf` |
| `over` | `Tip`, `hint` with `crowded`, `Toast`, `Dialog`, `Ask`, `TitleBar`, `WindowButtons` | `.k-tip`, `.k-hint`, `.k-toast`, `.k-dialog`, `.k-ask`, `.k-titlebar` |
| `colour` | `Colour`, `Colours` | `.k-colour` |
| `wire` | what the breakers are drawn with: `breaker` through two holes of the page, the wires under it, dashed (`hidden`), one that goes on to other controls (`feed`), and the light that runs along that (`pulse`, `Sent`) | `.k-wires`, `.k-charge` |
| `press` | `Instrument`: the parts of a window that are pressed or dragged and are no control, by name | the main window's drawing |
| `theme`, `draw`, `line`, `icons` | the tokens and faces, the pen, lines of words set as CSS sets them, icons with a stroke of one pixel | `kit.css` |

The tokens are `ui/data/tokens.json`, the icons `ui/data/icons`, the keyboard `ui/data/keyboard.json`: all three are written by the
kit's own generators (`ui/tools`), so that a drawing and its control have one source.

`ui/tests/controls.rs` draws every one of them with the words of the kit's page, in the same places, and keeps the pictures;
`GHL_CONTROLS=2` writes them two pixels a point, to be laid beside the page's.

## What came from egui_component

The crate was started from [egui_component](https://github.com/March-mitsuki/egui_component) 0.4.0 (MIT, for egui 0.37;
[`LICENSE-egui_component`](LICENSE-egui_component)), components for egui after shadcn/ui's. From it are:

- the shape of a control: a builder made with what it cannot do without, then what may be left out, then the call that draws it;
- its list of what an interface needs, which the kit's map (`ui/kit/index.html`) goes through one by one;
- how a colour is read from what is typed and written back, and that a grey keeps the hue it was made with (`colour`);
- what a slider, a list that drops from its control and a dialog do under the pointer.

The looks, the drawing, the text editing and the rule that a control keeps nothing are this crate's.
