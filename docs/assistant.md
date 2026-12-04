# Assistant

The **Assistant** panel at the window's right edge is a conversation with an AI model that works
on the open job (the *commessa*): ask it to add items, set the customer or the dates, split a
window, change the glass, calculate or price the job, and it does so through FrameCraft's own
commands. The incumbent has no such panel.

The panel shows by default. View ▸ **Assistant** hides or shows it.

## How it works

1. What you write goes to the model with instructions that describe FrameCraft and a job, and list
   every command with its parameters (`framecraft-cli commands` prints the same list).
2. The model answers in text, or asks for commands to run through its one tool, `run_command`
   (`{"command": "position.add", "params": {"width": 1200, "height": 1400}}`).
3. The window runs each command exactly as a menu would. The status bar says so, and every edit is
   one undo step: Edit ▸ Undo takes the assistant's changes back one by one. The result, or the
   error, goes back to the model, which goes on until it answers in text.

The panel lists each command the assistant ran, marked • when it worked and a red × when it
failed; unfold one to see its parameters and result. **Stop** cancels the request on its way, and the commands not yet run never run. **New
chat** starts over. One message leads to at most 40 requests; then the assistant stops and says
so.

## What it asks first

A command that reads or writes a file on disk (one that takes a `path`: open, save as, import,
export, print to PDF), or closes a job without saving it, runs only when you press **Allow** on the
card the panel shows. **Don't allow** tells the model you declined. A `command.batch` holding such
a command asks too. Started with automation roots, the window's file access limits apply to the
assistant's commands as to everything else.

## Endpoint, model and key

**Settings…** in the panel sets them:

| Setting | Default | What |
|---|---|---|
| Endpoint | `https://openrouter.ai/api/v1` | Any server that speaks OpenAI's chat completions API with tools: OpenRouter, OpenAI (`https://api.openai.com/v1`), or a server on this computer (`http://localhost:11434/v1`). The full address (`…/chat/completions`) works too |
| Model | `deepseek/deepseek-v4.1-flash` | The model as the endpoint names it. It must support tool calls |
| API key | none | The endpoint's key. A server on this computer may need none |

**OpenRouter defaults** puts the default endpoint and model back. On OpenRouter an answer may take at most 16,384
tokens, its reasoning included; other endpoints get no limit, since OpenAI's reasoning models
refuse the parameter.

The settings are kept in the `[assistant]` table of `settings.toml` in FrameCraft's settings
folder (`%APPDATA%\FrameCraft` on Windows); on Linux and macOS the file is readable by its owner
only. The environment variable `FRAMECRAFT_AI_KEY`, when set, is used instead of the saved key and
is never written to the file. The key is never logged or shown in `ui.inspect`.

The endpoint must be `https://`, or `http://` to this computer: a key sent in the clear to another
machine could be read on the way.

## Network

Requests go through the system's `curl`, as [Check for updates](updates.md) does, so FrameCraft
links no networking code. The key and the request are written to curl's standard input, never its
command line. Redirects are not followed, so the key goes to the endpoint's server only. A request
gives up after five minutes. The browser build has no curl: its panel says it cannot reach an
endpoint.

What you write, the instructions, and the commands' results (the job's data, prices included) are
sent to the endpoint. Choose one whose terms suit your data.

## Driving it

`ui.set {"assistant": false}` hides the panel. `ui.set {"assistantInput": "…", "assistantAction":
"send"}` sends a message as if typed. `assistantAction` also takes `stop`, `clear`, `allow`, `deny`,
`settings` and `closeSettings`, and `assistantSettings {endpoint?, model?}` changes the settings
(the key only in the window or `FRAMECRAFT_AI_KEY`). `ui.inspect` reports `assistant`:

| Field | What |
|---|---|
| `endpoint`, `model` | The settings |
| `hasKey`, `keyFrom` | Whether requests can go out; `settings`, `environment` or `none` |
| `busy`, `waiting` | Working on a message; a request on its way |
| `messages`, `rounds` | Messages in the conversation; requests since your last message |
| `last` | The model's last text |
| `error` | Why the last request got no answer, or why it stopped |
| `ask` | The command waiting for Allow: `command`, `params` |
| `input`, `inputFocused` | The message box's text; whether it has the keyboard focus |
| `settings` | Whether the settings window is open |
| `tokens`, `cost` | What the conversation used so far, as the endpoint counts it |

`assistant.inspect` returns that state with the conversation as sent to the model (without the
instructions).
