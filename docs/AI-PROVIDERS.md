# AI providers

Monster AI has no built-in service. You connect one or more under **Settings → AI providers**, and MonsterFX talks to them directly.

## FreeLLMAPI

FreeLLMAPI runs on your own computer or server and routes requests to free models.

1. Start FreeLLMAPI and create a key in it.
2. Choose **FreeLLMAPI** in MonsterFX. The address starts as `http://localhost:3001/v1`; change it if yours differs.
3. Paste the key, keep the model on `auto` (or pick `auto:fast` or `auto:smart`), and press **Save and test**.

MonsterFX uses `/v1/models` and `/v1/chat/completions` with a bearer key, and reads the `X-Routed-Via` header to show which model and provider answered.

## Other services

| Service | Protocol | Address |
|---|---|---|
| OpenAI, OpenRouter, Groq, Together, Fireworks, Mistral, DeepSeek, Cohere, xAI | OpenAI chat completions | filled in |
| Anthropic | Messages | filled in |
| Google Gemini | generateContent | filled in |
| Ollama, LM Studio | OpenAI chat completions | `localhost`, no key |
| Custom | OpenAI or Anthropic compatible | yours |

## What the test does

**Test connection** sends real requests: it checks the address and encryption, reaches the server, checks the key, lists models, asks for a short reply, a streamed reply, a tool call, strict JSON and, for models that may see pictures, the colour of a tiny image. The results decide which features MonsterFX uses with that model. A model without tool support still works: MonsterFX asks for structured JSON and checks it the same way.

## Which model answered

Each reply shows the connection, the model you selected, the model requested, and the actual model and provider. The last two come only from what the service reports. If it reports nothing, MonsterFX says "Not reported by provider".

## Tasks and fallbacks

You can give each task (questions, timeline edits, beat edits, typography, effects, analysis, looking at frames) its own model, and list fallbacks. Failed requests are retried with growing pauses. MonsterFX switches to a fallback only if you listed one, and says so in the conversation.

## How edits work

The model never edits directly. It can only call a fixed set of tools, each with checked arguments. The result is a proposal that you can play, compare, apply or discard. An applied proposal is one undo step. Replies are never run as commands or code.

## Privacy and keys

- Keys are stored in Windows Credential Manager. They are never written to projects, logs or diagnostics, are not sent back to the interface, and go only to the address they were saved for. Redirects to another host are not followed with a key.
- **Remove** deletes the stored key. Also revoke it at the provider if you no longer need it.
- An address without HTTPS is refused unless it is on your computer or local network, or you allow it for that connection.
- A message sends your text, a summary of the timeline and the tool results the model asks for. Clip and file names can be hidden, and still frames blocked, under **AI privacy**. Media files are never uploaded. When frames are allowed, Monster AI can also look at a small sheet of stills (at most 20) from a file in the project, such as a reference video.
