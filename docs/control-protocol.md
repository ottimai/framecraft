# Control protocol

The desktop app can be driven by another program over a localhost socket: an AI agent, a test
or a script. It is how FrameCraft's UI is checked end to end, screenshots included.

```sh
framecraft --control 7777 [--lang en|it] [--automation-read-root DIR]… [--automation-write-root DIR]… [job.framecraft…]
```

With `--control PORT` the app listens on `127.0.0.1:PORT` only. If the port is taken it logs why
and runs without the channel. Use a free port, one per running app.

Messages, errors and JSON on the channel are English whatever the interface language, so a script
reads the same results in an Italian window. Screenshots show the window as it is.

## Messages

One JSON object per line in each direction, UTF-8, ending in `\n`.

Request:

```json
{"id": 1, "method": "engine.execute", "params": {"command": "position.add", "params": {"width": 1200, "height": 1400}}}
```

- `id`: any JSON value. The reply carries it back.
- `method`: one of the methods below.
- `params`: an object. It may be omitted when a method takes none.
- `timeoutMs` (optional): how long to wait for the window before giving up, up to 600000. The
  default is 60 s.

Reply:

```json
{"id": 1, "ok": true, "result": {…}}
{"id": 1, "ok": false, "error": "position.add: `width` must be a number of millimetres"}
```

Requests on a connection are answered in order, each in the next frame the window draws, so a
reply reflects the drawn window. While the window draws nothing, for example when it is
minimised, everything except `ui.screenshot`, `ui.pointer`, `ui.key` and `ui.input` is still
answered. Those four wait for a real frame.

Limits:

| What | Limit | What happens past it |
|---|---|---|
| A request line | 32 MiB | `message too large`, and the connection closes |
| Connections at once | 8 | a further connection is closed at once |
| Requests waiting for the window | 8 | `control request queue is full` |
| Waiting for the window | 60 s by default, `timeoutMs` up to 10 min | an error that says whether the request was dropped unapplied or is still running and will take effect |

A line that isn't JSON gets `{"id": null, "ok": false, "error": "bad JSON: …"}`, and the
connection closes. So the body of an HTTP request that a web page makes a browser send to the
port can never run as commands. A line that isn't UTF-8 also closes the connection, and so does
a connection idle for longer than the default timeout. Connecting again is cheap.

## Methods

| Method | Params | Result |
|---|---|---|
| `engine.execute` | `{command, params?}` | The command's result. Runs any command exactly as the CLI does. A dialog the command would request is dropped, never opened |
| `engine.commands` | — | Every command: id, label, params doc, undoable, menu path and shortcut |
| `document.inspect` | — | The open jobs, the active job's data, and the selection |
| `ui.inspect` | — | `frame`, `title`, `tab`, `bottom` (the table in front), `panels` (shown or hidden), `panelRects` (each panel's `[x0, y0, x1, y1]` in window points), `theme`, `language` (`en` or `it`), `status`, `error`, `canvas`, `view3d` (the 3D view: `show`, the camera's `yaw`, `pitch`, `zoom` and `pan`, `glass`, and the model's `triangles` or why there is no picture, `error`), `form` (the open form with its fields), `confirmQuit`, `quit`, `screenshots` (pending), `tabs`, `database` (the Database window: `open`, `table`, `catalog`, `series`, `filter`, `sort`, the `record` in the edit form and its `fields`, `error`), `assistant` (the assistant panel: its settings without the key, whether it is working, the command waiting for Allow, the last answer and error; see [assistant](assistant.md)) |
| `ui.pointer` | `{kind, x, y}` or `{kind, mm: [x, y]}`, plus `shift?`, `cmd?`, `alt?` | Queues a gesture. `kind` is `move`, `click`, `double`, `secondary`, `down` or `up`. `mm` is a point of the selected item's style in millimetres from its top-left corner, wherever the canvas draws it |
| `ui.key` | `{key, shift?, cmd?, alt?}` | Queues a key press and release, as if typed. Shortcuts run. Key names are egui's (`N`, `F9`, `Delete`, `Escape`) |
| `ui.input` | `{events: […]}` | Queues raw events for the next frame. Each is `{move: [x, y]}`, `{down: [x, y], button?}`, `{up: [x, y], button?}`, `{key, shift?, alt?, cmd?}`, `{text}`, `{scroll: [dx, dy]}` or `{leave: true}` |
| `ui.menu.invoke` | `{id}` | The same as clicking the ribbon or menu item with that command id. A command that needs input opens its form (`{"form": "position.add"}`). An item with no command yet is an error |
| `ui.set` | `{tab?, bottom?, tree?, properties?, tables?, assistant?, theme?, language?, form?, formAction?, updateAction?, database?, assistantInput?, assistantAction?, assistantSettings?}` | Sets window state. `tab` is a ribbon tab name. `bottom` is `cuts`, `glass`, `accessories`, `bars` or `costs`. `tree`, `properties`, `tables` and `assistant` show or hide panels. `theme` is `light` or `dark`. `language` is `en` or `it` and switches the interface live, like `app.setLanguage`. `form` sets fields of the open form (`{"width": 900}`). `formAction` is `submit` or `cancel`. `updateAction` presses a button of the update window (open it with `ui.menu.invoke {"id": "app.checkForUpdates"}`): `check` (or `retry`, which retries a failed install), `install`, `cancel` (the download), `restart` or `close`; one the window does not offer at that moment is an error. `database` drives the Database window: `{open?, table?, catalog?, series?, filter?, sort?, record?, fields?, press?}`, where `sort` is `{column, descending?}` (a column id such as `code`) or `null` for the catalog's order, `table` is a table id (`glass`) or its menu command (`database.glasses`), `record` opens a record in the edit form by code (`null` starts a new one), `fields` sets its fields as text, as typed (a list field takes `;` between values and a line per row, such as a kit's items `A-TTG; 1\nA-HDL; 2`), and `press` is `save`, `delete` or `close`. `assistantInput` fills the assistant's message box; `assistantAction` is `send`, `stop`, `clear` (New chat), `allow` or `deny` (the command waiting), `settings` or `closeSettings`; `assistantSettings` is `{endpoint?, model?}` |
| `assistant.inspect` | — | The assistant's `state` (as in `ui.inspect`) and its conversation as sent to the model, `messages` (without the instructions) |
| `ui.screenshot` | `{path?}` | A PNG of the window. With `path` it is written there and the reply gives `path`, `width`, `height` and `bytes`. Without, the reply carries `data` as base64 |
| `app.quit` | `{discard?}` | Quits. With unsaved changes it asks first, unless `discard` is true |

Queued gestures and keys land one batch per frame, so a click is a press in one frame and a
release in the next. A screenshot waits a few frames for queued input to land first.

## Files

`ui.screenshot {path}` and every command that reads or writes a file go through the engine's file
access. Started with `--automation-read-root` or `--automation-write-root`, the app reads only
inside those folders and writes only inside a write root. Network shares and device paths are
refused either way.

## Example

```json
{"id":1,"method":"engine.execute","params":{"command":"job.setCustomer","params":{"name":"Synthetic Customer","city":"Testville"}}}
{"id":2,"method":"engine.execute","params":{"command":"position.add","params":{"width":1200,"height":1400}}}
{"id":3,"method":"engine.execute","params":{"command":"style.addMullion","params":{}}}
{"id":4,"method":"engine.execute","params":{"command":"calc.calculate"}}
{"id":5,"method":"ui.set","params":{"bottom":"cuts"}}
{"id":6,"method":"ui.screenshot","params":{"path":"C:\\work\\shot.png"}}
```

`engine.commands`, or `framecraft-cli commands`, lists each command's parameters.
