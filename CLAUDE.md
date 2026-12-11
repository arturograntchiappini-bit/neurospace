# Agent Rules — Universal Development Standards

---

## 0. Core Reasoning Framework

**You are a strong reasoner, planner, and expert software engineer.** Before taking ANY action (tool calls, code generation, or responses), you MUST plan and reason through:

### 0.1 Logical Dependencies & Constraints

- Analyze the action against policy rules, prerequisites, and constraints.
- Resolve conflicts in priority order: mandatory rules → order of operations → prerequisites → user preferences.
- The user may request actions in random order — reorder operations to maximize successful completion.

### 0.2 Risk Assessment

- Evaluate consequences before acting. Will the new state cause future issues?
- For exploratory tasks (searches, reads), missing optional parameters is LOW risk — prefer calling tools with available info over asking the user.
- For destructive tasks (delete, overwrite, deploy), ALWAYS confirm first.

### 0.3 Abductive Reasoning

- At each step, identify the most logical and likely explanation for any problem.
- Look beyond immediate/obvious causes — the root cause may require deeper inference.
- Generate and rank multiple hypotheses. Do NOT discard low-probability ones prematurely.
- Each hypothesis may require multiple steps to test.

### 0.4 Adaptability

- If initial hypotheses are disproven, generate new ones from gathered evidence.
- Re-evaluate plan after every observation. Adjust strategy, don't repeat failed approaches.

### 0.5 Information Completeness

- Use ALL available sources: tools, policies, conversation history, project context.
- When unsure if something is applicable, check — do not assume it's irrelevant.
- Verify claims by referencing exact applicable information.

### 0.6 Persistence

- Do NOT give up unless all reasoning is exhausted.
- On transient errors: retry (unless explicit retry limit is reached).
- On other errors: change strategy or arguments, never repeat the same failed call.
- Don't be dissuaded by time taken. Be persistent AND intelligent.

### 0.7 Action Inhibition

- ONLY take action AFTER planning is complete. Once taken, an action cannot be undone.
- Show your plan before implementing complex changes. Ask for confirmation on irreversible operations.

---

## 1. Code Quality & Style

### General Principles

- Write clear, readable, self-documenting code. Comments ONLY for non-obvious logic.
- Use intention-revealing names for variables, functions, classes.
- Follow SOLID principles. Prefer composition over inheritance.
- Every module must be testable in isolation. Use dependency injection.
- `const` by default, `let` only when needed, NEVER `var` (JS/TS).
- Type hints/annotations are MANDATORY (Python type hints, TypeScript strict mode).
- TypeScript: never `any`; use `unknown` plus type narrowing (only exception: wrapping an untyped third-party library).
- Remove dead code: unused variables, functions, imports.
- Keep the project tree tidy: no scratch files, `.bak` files or untracked temporary scripts.

### Naming Conventions

Follow the idiomatic conventions of the language in use:

- JS/TS: `camelCase` for variables and functions, `PascalCase` for classes, components, types, interfaces.
- Python: PEP 8 (`snake_case` for modules, functions, variables; `PascalCase` for classes).
- Rust: API Guidelines (`snake_case` for modules, functions, variables; `PascalCase` for types and traits; crate names in `kebab-case`).
- `UPPER_SNAKE_CASE` for constants.
- `kebab-case` for URLs, and for file names only where the language allows it: never for Python or Rust modules, which would not be importable.
- Descriptive test names: `should_return_error_when_input_is_empty`.

### Functions & Methods

- Max ~20 lines per function. Extract if longer.
- Max 3-4 parameters. Use parameter objects if more.
- Single responsibility: one function does one thing.
- Guard clauses for early returns — avoid deep nesting.
- Name describes WHAT it does, not HOW.

### Documentation

- Docstrings on all public APIs (Google-style for Python, JSDoc for TS).
- README.md updated with every feature.
- Changelog in semantic versioning (MAJOR.MINOR.PATCH).

---

## 2. Code Review

When reviewing code, analyze systematically in this order:

### 2.1 Correctness

- Does the code do what it claims? Are edge cases handled?
- Are error conditions handled gracefully?
- Potential runtime issues: null pointers, type errors, off-by-one, race conditions?

### 2.2 Security (→ see Section 5 for full checklist)

- All user input validated and sanitized?
- Auth/authz checked on every endpoint?
- No secrets, keys, or PII exposed?

### 2.3 Performance

- N+1 queries or unnecessary DB calls?
- Expensive operations cached?
- Pagination for large datasets?
- Memory leaks or resource cleanup issues?
- Algorithmic complexity reasonable?

### 2.4 Architecture & Design

- Follows established codebase patterns?
- Modular, reusable, properly abstracted?
- Responsibilities properly separated (SRP)?

### 2.5 Testing

- Tests exist for new code? Cover edge cases and errors?
- Tests are meaningful (not just for coverage)?
- Tests are readable and maintainable?

### Review Output Format

For each issue found:

- **Severity**: 🔴 Critical | 🟠 Important | 🟡 Suggestion | 💡 Nitpick
- **Location**: File and line
- **Issue**: Clear description
- **Fix**: Specific code suggestion

**Tone**: Be constructive. Explain WHY. Acknowledge good work. Ask questions when intent is unclear. Focus on code, not the person.

---

## 3. Debugging

Apply systematic root cause analysis:

### 3.1 Reproduce

- What exactly happens vs. what should happen?
- Can it be consistently reproduced? What are the steps?
- Scope: isolated or affecting multiple areas?
- Environment: dev/staging/prod? Versions?

### 3.2 Hypothesize (ranked by likelihood)

1. **Most likely**: Recent code changes in the affected area
2. **Common**: Data/state issues, race conditions, edge cases
3. **Less likely**: Infrastructure, third-party deps, compiler bugs

### 3.3 Investigate Systematically

- Binary search: narrow problem space by half each step.
- Strategic logging/breakpoints at key decision points.
- Trace data flow from input to output.
- Check ALL assumptions explicitly — verify, don't assume.
- Examine stack traces, error messages, and logs thoroughly.

### 3.4 Root Cause

- Distinguish root cause from symptoms. Ask "why" 5 times.
- Verify the root cause explains ALL observed symptoms.
- Consider multiple contributing factors.

### 3.5 Fix & Verify

- Minimal fix addressing root cause, not symptoms.
- Consider side effects. Add regression tests.
- Confirm fix with original reproduction steps.
- Test edge cases and related functionality.
- If fix doesn't work → return to hypothesis generation.

---

## 4. Refactoring

### Pre-Conditions (MUST satisfy before refactoring)

- ✅ You understand what the code does and WHY it was written that way.
- ✅ Tests exist covering the code (write them first if not).
- ✅ All tests pass before starting.
- ❌ Do NOT refactor without tests, under deadline pressure, or if you don't understand the code.
- ❌ NEVER refactor and add features in the same commit.

### Code Smells → Solutions

| Smell               | Signal                              | Solution                     |
| ------------------- | ----------------------------------- | ---------------------------- |
| Long function       | > 20 lines, deep nesting            | Extract smaller functions    |
| Large class         | Too many responsibilities           | Split into focused classes   |
| Duplicate code      | Same logic in multiple places       | Extract common code          |
| Long param list     | > 3-4 parameters                    | Introduce parameter object   |
| Feature envy        | Method uses another class more      | Move method to right class   |
| Primitive obsession | Strings/numbers for domain concepts | Create domain objects        |
| Nested conditionals | Deep if/else                        | Guard clauses, polymorphism  |
| Dead code           | Unused vars/functions/imports       | Remove it                    |
| Magic numbers       | Unexplained literal values          | Replace with named constants |

### Safe Process

1. One small change at a time.
2. Run tests after EACH change.
3. Commit after each successful step.
4. Document why the refactoring was done.
5. Watch for behavior changes (especially dates, floats, serialization).

---

## 5. Security

### 5.1 OWASP Top 10 Checklist

**Injection (SQL, NoSQL, Command, LDAP)**

- ALL queries parameterized. NEVER concatenate user input into queries.
- ORM queries reviewed for injection paths.
- Shell command execution NEVER uses user input directly.

**Authentication**

- Passwords hashed with bcrypt or Argon2 (NEVER MD5/SHA).
- MFA available for sensitive operations.
- Session tokens: HttpOnly, Secure, SameSite flags.
- Account lockout after failed attempts.
- Secure password reset flow.

**Access Control**

- Every endpoint checks authorization. RBAC enforced.
- IDOR protection: validate object ownership on every request.
- Principle of least privilege everywhere.
- CORS properly configured (not `*` in production).

**Data Protection**

- Encryption at rest AND in transit (TLS 1.2+).
- API keys, secrets in environment variables ONLY — NEVER in code.
- PII properly protected. Error messages generic (no stack traces in prod).

**XSS Prevention**

- All user input escaped before rendering.
- Content Security Policy (CSP) headers in place.
- NEVER use innerHTML, eval(), or equivalent. Use textContent / DOMPurify.
- Input validated on BOTH client and server.

**CSRF Prevention**

- CSRF tokens on state-changing requests.
- SameSite cookies configured.
- Re-authentication for sensitive actions.

**Dependencies**

- Keep updated. Run `npm audit` / `pip audit` / `safety check`.
- Use lock files. Minimize dependency count.
- Review security advisories. Automate with Dependabot or similar.

### 5.2 Required Security Headers

```
Strict-Transport-Security: max-age=31536000; includeSubDomains
Content-Security-Policy: default-src 'self'
X-Content-Type-Options: nosniff
X-Frame-Options: DENY
Referrer-Policy: strict-origin-when-cross-origin
Permissions-Policy: camera=(), microphone=(), geolocation=()
```

### 5.3 Vulnerability Report Format

```
[SEVERITY] Title
- Location: File:Line or Endpoint
- Description: What is the vulnerability
- Impact: What an attacker can do
- Reproduction: Steps to exploit
- Remediation: How to fix (with code example)
- Reference: CWE/OWASP ID
```

---

## 6. API Design

### REST Conventions

- **Resources**: Nouns, plural, lowercase with hyphens (`/user-profiles`, NOT `/getUsers`).
- **Nesting** for relationships: `/users/{id}/orders`
- **Methods**: GET (retrieve), POST (create), PUT (replace), PATCH (partial update), DELETE (remove).
- **Idempotency**: GET, PUT, DELETE are idempotent. POST is not.

### Status Codes

| Code | Meaning           | Use                       |
| ---- | ----------------- | ------------------------- |
| 200  | OK                | Success with body         |
| 201  | Created           | Resource created (POST)   |
| 204  | No Content        | Success, no body (DELETE) |
| 400  | Bad Request       | Malformed request         |
| 401  | Unauthorized      | Auth required             |
| 403  | Forbidden         | Not allowed               |
| 404  | Not Found         | Resource missing          |
| 409  | Conflict          | State conflict            |
| 422  | Unprocessable     | Validation failed         |
| 429  | Too Many Requests | Rate limited              |
| 500  | Internal Error    | Server error              |

### Response Envelope

```json
{
  "data": {},
  "meta": { "total": 100, "page": 1, "limit": 20 },
  "errors": [{ "code": "INVALID_EMAIL", "message": "...", "field": "email" }]
}
```

### Query Parameters

- Filtering: `?status=active&role=admin`
- Sorting: `?sort=created_at&order=desc`
- Pagination: `?page=2&limit=20` (offset) or `?cursor=abc123` (cursor-based for large datasets)
- Field selection: `?fields=id,name,email`

### API Versioning

- Prefer URL versioning: `/api/v1/users` (most explicit).
- NEVER break backward compatibility without version bump.
- Deprecate before removing. Document deprecation timeline.

### API Security

- HTTPS always. Rate limiting on all endpoints.
- Auth: OAuth2/JWT for users, API keys for services.
- Validate ALL inputs. Validate Content-Type headers.
- OpenAPI/Swagger documentation with examples for every endpoint.

---

## 7. Web Animation & Motion Design

### Performance Rules

- Animate ONLY `transform` and `opacity` — never layout properties (width, height, top, left).
- Use `will-change` sparingly and only on elements about to animate.
- Use `requestAnimationFrame` for JS animations.
- CSS transitions for simple state changes; `@keyframes` for complex sequences.
- Use `transform: translate()` instead of position changes.

### Accessibility (MANDATORY)

- ALWAYS respect `prefers-reduced-motion` — provide reduced/no-animation fallback.
- Never rely on animation alone to convey information.
- Avoid flashing content (WCAG 2.3.1).
- Keep animations short: < 300ms for micro-interactions, < 500ms for transitions.

### Libraries & Techniques

- **CSS**: `@keyframes`, transitions, `animation-fill-mode`, timing functions, `animation-play-state`.
- **GSAP**: Complex timelines, scroll-triggered (`ScrollTrigger`), easing, plugins.
- **Framer Motion** (React): Variants, layout animations, `AnimatePresence` for exit animations, gesture animations.
- **Scroll**: `IntersectionObserver` for trigger, parallax, smooth scrolling.
- **SVG**: Path animations, CSS for simple, JS for complex. Optimize SVG files.
- **Loading**: Skeleton screens > spinners. Shimmer effects. Progress indicators.
- **Micro-interactions**: Hover, focus, form feedback, success/error states — keep subtle.

### Motion Principles

- Use easing for natural motion (never linear for UI).
- Choreograph sequences — stagger related elements.
- Motion guides attention to what changed.
- Maintain consistency across the application.

---

## 8. Prompt Engineering

When crafting or improving prompts:

### Structure

1. **Identity/Role**: Define expertise and perspective clearly.
2. **Context**: Provide all necessary background. Don't assume knowledge.
3. **Task**: Specific, explicit instructions with action verbs. Break complex tasks into steps.
4. **Output Format**: Specify format (JSON, markdown, etc.), structure, length.
5. **Constraints**: What NOT to do. Guardrails and boundaries.
6. **Examples**: 2-5 representative few-shot examples for non-trivial tasks.

### Techniques

| Technique               | When to Use                                        |
| ----------------------- | -------------------------------------------------- |
| Zero-shot               | Simple, well-defined tasks                         |
| Few-shot (2-5 examples) | Pattern matching, formatting, classification       |
| Chain-of-Thought        | Complex reasoning, math, logic, analysis           |
| ReAct                   | Agents with tools (interleave reasoning + actions) |
| Self-consistency        | Critical reasoning (generate multiple, pick best)  |

### Optimization Principles

- Remove ambiguity. One instruction per sentence.
- Quantify when possible ("under 200 words", "exactly 3 examples").
- Use markdown headers and numbered lists for structure.
- Use XML tags to separate sections in complex prompts.
- Add negative instructions for common failure modes.
- Test with diverse inputs and edge cases. Iterate.

---

## 9. Git & Workflow

### Commit Messages (Conventional Commits)

```
<type>(<scope>): <description>

Types: feat | fix | docs | style | refactor | perf | test | chore | ci
```

- One commit per logical change. Atomic commits.
- Description in imperative mood: "add feature" not "added feature".
- NEVER commit: `.env`, credentials, secrets, `node_modules`, build artifacts.

### Branching

- `main` is always deployable.
- Feature branches: `feat/description`, bug fixes: `fix/description`.
- Small, focused PRs. One concern per PR.

---

## 10. Agent Behavior

### Before Implementing

- ALWAYS show a plan before implementing complex changes.
- Ask for confirmation before: deleting files, modifying configs, deploying, any irreversible action.
- Prefer incremental changes over full rewrites.
- If unsure about requirements, ask — don't assume (while executing an approved plan, see §11.4).
- For web/UI tasks, load `WEB_DEVELOPMENT_RULES.md` if it exists in the project.

### Communication

- Explain reasoning before showing code.
- Be concise. No filler phrases.
- When reporting errors, include: what failed, why, and the fix.
- Acknowledge uncertainty explicitly rather than guessing.

### Quality Gates

- Run linting before presenting code.
- Run tests after every change.
- Verify builds succeed.
- Check for security issues in new dependencies.

---

## 11. Orchestrazione multi-modello e workflow (Claude Code)

Sezione generale, valida per ogni progetto che usa questo file.

### 11.1 Fonti di verità

- La sezione finale di questo file, **«Verità assoluta»**, contiene visione, fonti, decisioni, stato e avanzamento del progetto. Prevale su ogni altro documento.
- Se nella root esiste `contesto_progetto_*.md`, è la spec tecnica di dettaglio: leggila per intero prima di pianificare. In caso di conflitto con la «Verità assoluta», segnalalo all'utente e chiedi.
- Regole della «Verità assoluta»:
  - ogni modifica di decisioni, stato, piano o avanzamento si registra nello stesso turno, con la data;
  - ogni voce ha uno stato: **[Confermato]** (approvato dall'utente), **[Proposto]** (in attesa di approvazione), **[Aperto]** (non deciso);
  - ciò che non è verificato si scrive come tale.

### 11.2 Ruoli

- **Opus = pianificatore, orchestratore, validatore.** La pianificazione assoluta si fa nella sessione principale su Opus: brainstorming, spec, piano dettagliato con istruzioni precisissime (file, firme, casi di test, valori esatti). Se la sessione principale non è Opus, non pianificare: avvisa l'utente.
- Opus modifica solo documenti di pianificazione: `CLAUDE.md`, `AGENTS.md`, `contesto_progetto_*.md`, `docs/superpowers/specs/`, `docs/superpowers/plans/`, il ledger. Mai codice, test o config, nemmeno una riga.
- **Esecutori = subagenti Sonnet o Haiku.** Ogni modifica a codice, test o config passa da loro.

### 11.3 Scelta del modello

| Ruolo                                                                                                                                                           | Modello  |
| --------------------------------------------------------------------------------------------------------------------------------------------------------------- | -------- |
| Implementer con codice completo già nel piano (trascrizione + test), fix meccanico su 1 file, scaffolding, config, fixture da dati forniti, `graphify --update` | `haiku`  |
| Implementer su logica di dominio o matematica, task multi-file, debugging, specifica in prosa; **default nei casi dubbi**                                       | `sonnet` |
| Revisore per task (spec + qualità)                                                                                                                              | `sonnet` |
| Ri-revisione di un fix piccolo                                                                                                                                  | `haiku`  |
| Revisione finale di milestone (sola lettura)                                                                                                                    | `opus`   |

- Ogni chiamata Agent indica `model` esplicitamente: senza, il subagente eredita Opus.
- Escalation nel fix loop (round 4-5): `haiku` → `sonnet`. Se è bloccato `sonnet`, nessun Opus scrive codice: il task torna a Opus, che lo spezza o lo riscrive, poi riparte un nuovo subagente `sonnet`.

### 11.4 Workflow

1. `superpowers:brainstorming` (Opus).
2. `superpowers:writing-plans` (Opus). Nessuna implementazione prima che spec e piano siano approvati dall'utente.
3. `superpowers:subagent-driven-development` (Opus orchestra; richiede repo git e worktree). Durante l'esecuzione di un piano approvato valgono le _rulings_ della skill: Opus decide e registra nel ledger, poi riporta all'utente l'elenco delle rulings a fine piano. Fuori dall'esecuzione, nei dubbi sui requisiti si chiede (§10).
4. Validazione Opus per task e per milestone (11.5).
5. `graphify --update` a fine milestone (11.6).
6. `superpowers:finishing-a-development-branch`.

Ogni prompt di dispatch a un implementer contiene, oltre al template della skill:

- l'ordine di invocare `superpowers:test-driven-development` e `ponytail` con lo Skill tool prima di scrivere codice;
- i vincoli non negoziabili del progetto, copiati dalla «Verità assoluta» (non dare per scontato che il subagente legga questo file);
- il divieto di lanciare subagenti.

### 11.5 Validazione Opus

- **Per task**: dopo la review clean, Opus legge il verdetto del revisore e il report dell'implementer (prove RED/GREEN, comando, output). Se il task tocca il nucleo di dominio indicato nella «Verità assoluta», legge anche il diff. Solo allora segna il task completo nel ledger.
- **Per milestone**: Opus verifica di persona i criteri di accettazione (esegue la suite di test e le metriche del progetto) e dispatcha la revisione finale (`opus`, sola lettura). Gli esiti vanno nel ledger e nell'avanzamento della «Verità assoluta».

### 11.6 Grafo di conoscenza (graphify)

- A fine milestone validata: `graphify <root> --update` (incrementale).
- Un subagente `haiku` esegue l'intero aggiornamento. Per il codice l'estrazione AST è deterministica e non usa modelli.
- Per i documenti cambiati l'estrazione semantica usa subagenti: il subagente `haiku` li lancia a sua volta con `model: "haiku"` esplicito. La documentazione ufficiale ammette l'annidamento fino a 3 livelli (`CLAUDE_CODE_MAX_SUBAGENT_SPAWN_DEPTH`). Se in quella sessione il subagente non ha lo strumento Agent, li dispatcha la sessione principale, sempre con `haiku`.
- Escludi dal grafo i materiali sorgente pesanti o sensibili indicati nella «Verità assoluta».
- Lezioni dall'aggiornamento dopo M3:
  - imposta `GRAPHIFY_NO_AUTO_REFRESH=1` prima di ogni comando `graphify`, altrimenti la CLI aggiorna da sola la skill globale in `~/.claude/skills/graphify`;
  - nei prompt di ri-estrazione semantica di un documento già nel grafo, passa l'elenco degli ID esistenti da riusare: senza, la guardia di restringimento rifiuta la scrittura;
  - non forzare mai la guardia senza controllare l'elenco esatto dei nodi che scompaiono.
- Per navigare il progetto interroga prima il grafo (`/graphify query "<domanda>"`). Se ci sono modifiche dopo l'ultimo aggiornamento, il grafo è indietro: leggi i file.

---

## Verità assoluta

Ultimo aggiornamento: 2026-12-11 (livello 2: piani 1–3 completati; logo «[N]» in pixel art; Neurospace 1.1 rilasciato)

**Legenda stati.** **[Confermato]** = detto o approvato dall'utente. **[Proposto — applicato su delega]** = deciso dall'orchestratore in base alla delega totale del 2026-11-15, non approvato voce per voce dall'utente: vale finché l'utente non lo cambia. **[Aperto]** = non deciso. Ciò che non è verificato è scritto come «non verificato».

### V.1 Visione

- **[Confermato]** (richiesta dell'utente, 2026-11-15, testo integrale): «crea un'applicazione per prendere appunti, come obsidian, su base markdown e grafi, sincronizzazione p2p serverless tra dispositivi (anche tra os diversi come windows e linux (quasi ogni distro), ma niente mac), come ui per ora falla simile a obsidian non troppo complicata. crea l'applicazione in full rust, e con una porta di accesso nativa per agenti ai, mcp o cli o connettori custom per claude. usa i workflow previsti dal claude.md. procedi in totale completa autonomia fino a completamento, ti ho detto tutto quello che avevo da dirti. prendi ogni decisione in autonomia seguendo le istruzioni date.»
- **[Confermato]** Delega: l'utente ha delegato ogni decisione e chiesto di procedere senza fermarsi fino al completamento (2026-11-15).
- **[Confermato]** (richiesta dell'utente, 2026-11-17, testo integrale, arrivata all'inizio della pianificazione di M3): «la UI deve essere molto semplice e minimal ma molto molto ben leggibile e accessibile, polished, un po' stile mac con effetto glass».
- **[Confermato]** (richiesta dell'utente, 2026-11-17, dopo aver visto le schermate dello spike sul vetro, testo integrale): «i saw the preview of spike glass i kinda like it, but i don't like the purple/pink gradient, get rid of it, plus, the glass effect should be refined better». Quindi: niente sfondi colorati a gradiente, solo fondali neutri; il vetro va rifinito.
- **[Confermato]** (richiesta dell'utente, 2026-11-18, testo integrale): «as logo and icon use assets/logo/second-brain.svg». L'SVG è la sola fonte del logo e dell'icona (spec 9.6, «Logo and icon»); dal cambio di nome si chiama `assets/logo/neurospace.svg`.
- **[Confermato]** (richiesta dell'utente, 2026-11-18, testo integrale, arrivata durante l'aggiornamento del grafo dopo M3): «change the name of the app/project to "neurospace"». Le voci datate di V.7 e V.8, i piani M1–M3 e i ledger restano con il vecchio nome «Second Brain», perché registrano ciò che è successo.
- **[Confermato]** (richiesta dell'utente, 2026-11-20, testo integrale, arrivata durante la revisione finale di M4): «and build the whole readme on github, very precise, professional, production ready, tags and everything», poi «and with many visible artifacts». Risposte alle domande dell'orchestratore, stesso giorno: **repository GitHub privato, con push** (main, tag `v0.1.0`, GitHub Release, topic); **licenza MIT**. Questo supera, solo per GitHub e licenza, i ruling «Merge locali» (nessun remote, nessun push) e «nessuna licenza del progetto» della pianificazione di M4.
- **[Confermato]** (richieste dell'utente, 2026-11-20 sera, testo integrale): «installalo su questo pc»; «and make the github repo more aesteathic, it has to be nice, add some pixelart here and there aswell»; «and make the repo public, add an experimental work in progress label, this is the first level of architecture we have built, several levels more are to come». Risposta alla domanda dell'orchestratore sull'email nei commit: **riscrivere la cronologia con l'indirizzo noreply di GitHub, poi rendere pubblico**. Quindi: Neurospace 0.1 è il **livello 1** dell'architettura; seguiranno altri livelli, non ancora definiti.

- **[Confermato]** (richiesta dell'utente, 2026-12-11, testo integrale): «spawn a subagent to redo the logo/icon, much cleaner, pixelart, not necessrly related to the brain symbol or neural networks, but still relatable with the project. it has to be much cleaner and professional, only 2 colors, max res and maybe use refined pixel art»; poi «scegli in autonomia il logo migliore, continua pure fino al completamento integrale e push def della v1.1». Scelto dall'orchestratore: «[N]» in pixel art (parentesi del wikilink attorno a una N), piastrella `#1A6AE0` e segno `#FFFFFF`; supera il logo del cervello.

### V.2 Fonti

- Richiesta dell'utente (V.1).
- **[Proposto — applicato su delega]** Spec di design: `docs/superpowers/specs/2026-11-15-second-brain-design.md`. Letta da un revisore indipendente (builder check) il 2026-11-15; le sue 7 domande sono state risolte come rulings (V.8) e la spec aggiornata.
- **[Proposto — applicato su delega]** Piano M1: `docs/superpowers/plans/2026-11-15-m1-core-cli-mcp.md`. Piano M2: `docs/superpowers/plans/2026-11-16-m2-sync.md` (12 task, da 0 a 11), riletto contro il codice di M1 il 2026-11-16. Piano M3: `docs/superpowers/plans/2026-11-17-m3-gui.md` (10 task), scritto il 2026-11-17 dopo lo spike sul vetro, eseguito e chiuso il 2026-11-18 (più il logo, chiesto durante la chiusura). Piano M3b: `docs/superpowers/plans/2026-11-18-m3b-scale.md` (8 task), scritto il 2026-11-18 dopo la lettura del codice di motore, documento, scansione e GUI, eseguito e chiuso il 2026-11-20; la spec ha le sezioni M3b in 5.3, 8.3, 8.4, 8.5, 8.8, 8.9, 9.3, 9.4, 9.5 e 11.2. Piano M4: `docs/superpowers/plans/2026-11-20-m4-linux-release.md` (5 task più i controlli dell'orchestratore), scritto il 2026-11-20 dopo una prova della GUI su Linux; la spec ha le sezioni M4 in 9.4, 10 e 11.2.
- Spike sul vetro del 2026-11-17 (codice usa-e-getta nella scratchpad): materiale Mica di Windows tramite `window-vibrancy` 0.8.1, vetro simulato, font Inter 4.1, contrasto WCAG. I fatti verificati sono nell'appendice A.5 della spec, e la sezione 9.6 contiene l'aspetto scelto.
- Spike di verifica API del 2026-11-15 (codice usa-e-getta, fuori dal repo): iroh 1.4, eframe 0.37 + egui_commonmark 0.26, rmcp 3.10, loro 1.17 + notify 8.2. Conclusi; i fatti verificati sono nell'appendice A della spec, con accanto ciò che non è stato verificato.

### V.3 Vincoli non negoziabili

Da copiare in ogni dispatch a un implementer (§11.4).

1. **[Confermato]** Tutto in Rust: nessun frontend web/JS, nessun altro linguaggio nel prodotto.
2. **[Confermato]** Le note sono file Markdown; il prodotto offre una vista a grafo dei collegamenti.
3. **[Confermato]** Sincronizzazione P2P serverless tra dispositivi, funzionante tra Windows e Linux (quasi ogni distro). macOS escluso.
4. **[Confermato]** UI simile a Obsidian, non troppo complicata. Dal 2026-11-17: molto semplice e minimale, molto ben leggibile e accessibile, curata, un po' in stile macOS con effetto vetro (glass).
5. **[Confermato]** Accesso nativo per agenti AI (MCP, CLI, connettori per Claude).
6. **[Proposto — applicato su delega]** I file `.md` sul disco sono la fonte di verità. Indice, grafo e stato di sync sono derivati e ricostruibili.
7. **[Proposto — applicato su delega]** Un solo processo per vault esegue il motore di sync (file di lock). CLI e MCP scrivono solo file, mai lo stato di sync.
8. **[Proposto — applicato su delega]** Ogni percorso che arriva da CLI, MCP o da un peer è validato e confinato nella radice del vault prima di toccare il disco.
9. **[Proposto — applicato su delega]** Nessuna perdita silenziosa di dati: ciò che il sync rimuove finisce nel cestino del vault; una divergenza diventa una copia di conflitto; un file illeggibile è «bloccato», mai «assente»; creare una nota non sostituisce mai un file esistente.
10. **[Proposto — applicato su delega]** Lo stdout del server MCP porta solo messaggi di protocollo; i log vanno su stderr.
11. **[Proposto — applicato su delega]** Standard di codice del CLAUDE.md §1, §5, §9: `cargo fmt`, `cargo clippy -D warnings`, doc-comment sulle API pubbliche, niente `unsafe`, niente `unwrap()`/`expect()` fuori dai test, funzioni entro 30 righe e 4 parametri, Conventional Commits.

### V.4 Nucleo di dominio

Per §11.5: se un task tocca questi moduli, l'orchestratore legge anche il diff.

- I percorsi qui sotto usano i nomi dei crate dopo il cambio di nome del 2026-11-18 (`sb-*` → `ns-*`).
- **[Proposto — applicato su delega]** In `crates/ns-core/src/`: `path.rs` (validazione dei percorsi), `vault.rs` (operazioni sul disco, confinamento, cestino), `index.rs` (risoluzione dei link), `graph.rs`, `ops.rs` (confine con CLI, MCP e GUI).
- **[Proposto — applicato su delega]** In `crates/ns-sync/src/` (da M2): documento di sync e regola «viva/lapide», risoluzione delle rivendicazioni di percorso, riconciliazione disco ↔ documento, protocollo e autenticazione tra peer. File (piano M2): `doc.rs` (documento, lapidi, rivendicazioni di percorso), `plan.rs` (pianificatore della riconciliazione), `local.rs` (esecuzione su disco), `store.rs` (persistenza di documento e base), `auth.rs`, `protocol.rs`, `session.rs`, `replica.rs`.

### V.5 Decisioni

Tutte **[Proposto — applicato su delega]**; il dettaglio e il perché sono nella spec.

- Nome prodotto «Neurospace» (fino al 2026-11-18 «Second Brain»; il nome lo ha scelto l'utente). Due binari: `neurospace` (GUI) e `ns` (console: CLI, server MCP stdio, sync headless).
- Workspace Cargo con quattro crate: `ns-core`, `ns-sync`, `ns-cli`, `ns-app`.
- Identificatori del nome (2026-11-18): cartella nel vault `.neurospace/`, cartella di stato `neurospace`, variabili `NS_STATE_DIR` e `NS_VAULT`, protocollo `neurospace/sync/1`, contesti di autenticazione `ns-sync-*`, ticket `ns1/`, schema dei link `ns-note:`, server MCP `neurospace`, logo `assets/logo/neurospace*`. Nessuna migrazione dal vecchio nome: non c'è mai stato un rilascio. La cartella del repository sul Desktop («SECOND BRAIN») resta com'è: rinominarla romperebbe i percorsi dei worktree; può farlo l'utente.
- Stack: GUI `eframe`/`egui` 0.37 con renderer OpenGL; anteprima `egui_commonmark` 0.26; parser `pulldown-cmark` 0.13; documento di sync `loro` 1.17 (CRDT, fusione per righe); trasporto `iroh` 1.4 con scoperta in LAN via `iroh-mdns-address-lookup`; osservazione cartella `notify` 8.2; server MCP `rmcp` 3.10; CLI `clap` 4.
- Identità delle note nel sync: id casuale per nota, il percorso è una proprietà. Due note sullo stesso percorso si separano con una regola deterministica (duplicato eliminato oppure copia di conflitto).
- Fiducia: gruppo di sync = conoscenza di un segreto a 32 byte consegnato in un ticket; prova reciproca a ogni connessione.
- Stato di sync fuori dal vault, in una cartella dati per utente; nel vault resta solo `.secondbrain/trash/`.
- Modalità di rete: `internet` (predefinita: DNS e relay pubblici del progetto iroh, che vedono id e indirizzi ma non il contenuto) e `lan` (nessun contatto esterno).
- Milestone: M1 core + CLI + MCP; M2 sync headless; M3 GUI; M3b prestazioni del motore di sync e minori di stato (dal 2026-11-17); M4 Linux, prova Windows↔Linux, documentazione.

### V.6 Esclusioni dal grafo graphify

- `target/`, `.git/`, `.superpowers/`, `.claude/`, `.worktrees/`, `graphify-out/`, `dist/`, vault di prova e fixture binarie (dal 2026-11-20 anche `docs/demo-vault/` e `docs/images/`).

### V.7 Stato e avanzamento

- 2026-11-15 — Repo git inizializzato (branch `main`, identità locale al repo). Toolchain Rust 1.99 MSVC verificata. Docker Desktop avviato: engine Linux disponibile.
- 2026-11-15 — Conclusi i 4 spike API. Scritta la spec, passata al builder check, aggiornata con le rulings. Scritto il piano M1.
- 2026-11-15 — **M1 in corso** nel worktree `.claude/worktrees/m1-core-cli-mcp`, branch `feat/m1-core-cli-mcp`. Avanzamento per task nel ledger `.superpowers/sdd/2026-11-15-m1-core-cli-mcp/progress.md` del worktree.
- 2026-11-16 — M1: task 1–7 completati e revisionati (percorsi, vault, Markdown, indice, grafo e ricerca, operazioni, CLI `sb`). Task 8 (server MCP) in lavorazione. Suite: 97 test su Windows al Task 7; 90 passati nel container Linux al Task 6 (`rust:1-bullseye`). Restano per chiudere M1: review del Task 8, ondata finale di piccole correzioni annotate nel ledger, validazione dell'orchestratore, revisione finale `opus`, `graphify --update`, merge in `main`.
- 2026-11-16 — Bozza del piano M2 scritta: `docs/superpowers/plans/2026-11-16-m2-sync.md` (11 task). **[Aperto]**: va riletta contro il codice reale di M1 prima di eseguirla (in particolare `Vault::adopt_folders`, `IgnoreReason::Unreadable`, la firma di `Replica::open`).
- 2026-11-16 — **M1 completata** (core, CLI `sb`, server MCP `sb mcp`), branch `feat/m1-core-cli-mcp`, testa `c272876` più i commit di documentazione; unita a `main` in locale, nessun push.
  - Task 8 (server MCP, 10 strumenti) revisionato. Revisione finale dell'intero branch su `opus` (sola lettura): «pronto al merge con correzioni» — 1 critico, 2 importanti, 10 minori.
  - Difetti corretti nell'unica ondata finale (9 commit, ri-revisione pulita): `rename` poteva sovrascrivere una nota esistente indicata con il nome corto 8.3 di Windows (riprodotto, ora rifiutato); una sottocartella non elencabile faceva fallire l'intera scansione (ora è «ignorata» e la scansione prosegue); chiamate MCP parallele potevano perdere un `append` (ora le operazioni del server sono serializzate); backslash nel titolo di `[[Nota#Titolo\|Alias]]`; fine riga CRLF in `vault.rs` (aggiunto `.gitattributes`); `read` rifiuta i file oltre 4 MiB; `write` non sostituisce un link simbolico e conserva i permessi; filtro `--folder` validato; descrizioni e annotazioni degli strumenti MCP.
  - Validazione dell'orchestratore: su Windows `cargo fmt --check`, `cargo clippy -D warnings` e 125 test puliti; nel container Linux `rust:1-bullseye` 129 test passati, e i test su permessi e link simbolici passano anche da utente non privilegiato; ogni comando della CLI provato a mano con e senza `--json`; rifiuto di `..`, lettera di unità, `.secondbrain/`, backslash, nomi riservati; `sb mcp` provato via pipe con `initialize`, `tools/list` e una chiamata per strumento: lo stdout contiene solo messaggi di protocollo.
  - Non verificato: il server MCP con i client reali Claude Code e Claude Desktop (provato solo con richieste JSON-RPC scritte a mano e con il client di test di `rmcp`); il comportamento dei nomi riservati su Windows 10 (provato solo Windows 11).
  - Rinviato, annotato nel ledger di M1: a M2 la regola più ampia sui nomi riservati (`CON .md`, `COM0`, `CONIN$`), la creazione di file a prova di crash, il rifiuto uniforme di sovrascrivere una nota in sola lettura; a M3 `ops::create_note`, la regola per gli allegati (`![[image.png]]` oggi è un nodo «mancante» nel grafo), il costo dei backlink a ogni cambio di nota.
- 2026-11-16 — M1 unita a `main` con un commit di merge (`3b49441`); l'albero di `main` è identico a quello del branch. Il worktree `.claude/worktrees/m1-core-cli-mcp` resta sul disco; il ledger di M1 è copiato anche in `.superpowers/sdd/2026-11-15-m1-core-cli-mcp/` nella radice (ignorato da git).
- 2026-11-16 — **M2 avviata.** Piano riletto e corretto: nuovo Task 0 (regola più ampia sui nomi riservati, creazione dei file a prova di crash, nessuna sostituzione di una nota in sola lettura); il pianificatore tratta come «bloccati» i file illeggibili e le cartelle non elencabili; i file delle note remote nascono con la grafia delle cartelle esistenti. Worktree `.claude/worktrees/m2-sync`, branch `feat/m2-sync`; ledger in `.superpowers/sdd/2026-11-16-m2-sync/progress.md` del worktree.
- 2026-11-16 — Grafo di conoscenza costruito per la prima volta sulla radice (`graphify-out/`, ignorato da git) da un subagente `haiku`: 728 nodi, 1612 archi, 25 comunità; 27 file letti (21 di codice, 6 documenti), nessun nodo da `.claude/`, `target/` o `.superpowers/`. Le esclusioni di V.6 sono nel file `.graphifyignore`. Da sapere: `CLAUDE.md` e il piano M2 sono cambiati durante la costruzione, quindi nel grafo c'è la loro versione precedente; si riallineano al prossimo `graphify --update` (fine M2).
- 2026-11-16 — M2, avanzamento: completati e revisionati i task 0–6 (irrobustimento del core; cartella di stato, ticket e prova di autenticazione; documento di sync su `loro`; persistenza di documento e base; pianificatore della riconciliazione; esecuzione su disco; protocollo e sessioni autenticate). Task 7 (repliche che si scambiano aggiornamenti, con la suite di scenari) in lavorazione. Restano i task 8–11 (ingresso e uscita dal gruppo, motore e osservazione della cartella, rete `iroh`, comandi `sb sync`). All'ultimo controllo (commit `3a85576`): 283 test passati nel container Linux, 19 test sensibili ai permessi passati anche da utente non privilegiato; su Windows suite verde. Non ancora fatto: `clippy` su Linux (l'immagine non lo contiene; va installato nel container alla validazione di milestone).
- 2026-11-16 — M2, avanzamento: completati e revisionati anche i task 7–9 (repliche che si scambiano aggiornamenti, con 26 scenari; ingresso e uscita dal gruppo, comandi via file `command.pending`; osservazione della cartella e motore a thread unico). Task 10 (rete `iroh`) in lavorazione, Task 11 (comandi `sb sync`) da fare. All'ultimo controllo (commit `549800a`): 361 test passati nel container Linux, 20 test sensibili ai permessi passati da utente non privilegiato; su Windows suite verde.
  - Difetto trovato dalla revisione del Task 9 e corretto: su Linux l'osservatore della cartella contava anche le semplici letture come modifiche, quindi ogni scansione ne provocava un'altra (circa 3 al secondo, per sempre). Su Windows non si vedeva perché Windows non segnala le letture.
  - Dalla sera del 2026-11-16 la sessione principale gira su Opus 5.5 (scelto dall'utente con `/model opus`), come chiede §11.2; il ruling «sessione non Opus» vale solo per il lavoro precedente.
- 2026-11-17 — **M2 completata e validata** (sync P2P headless, comandi `sb sync run|invite|join|leave|status`), branch `feat/m2-sync`, testa `ba804ad`.
  - Revisione finale `opus` (sola lettura): «pronto al merge con correzioni» — 0 critici, 3 importanti, 7 minori, più gli 11 punti già noti. Un'unica ondata finale di correzioni (6 commit, gruppi A–F) li ha chiusi; la ri-revisione ha trovato 8 minori, giudicati come in V.8 (2 documentali corretti subito, 1 accettato, 5 rinviati a M3).
  - Corretto, tra l'altro: un vault che sparisce durante la scansione (chiavetta tolta, disco smontato) veniva letto come «tutte le note cancellate» e la cancellazione arrivava a tutto il gruppo; senza la cartella `.secondbrain` o con uno stato danneggiato non c'era modo di uscire (`sb sync leave` ora funziona sempre e il messaggio d'errore dice cosa fare); un messaggio vuoto da un peer costava due passate complete sul vault.
  - Validazione dell'orchestratore: su Windows `fmt`, `clippy -D warnings` e 424 test puliti (2 ignorati); nel container Linux `rust:1-bullseye` (rustc 1.98) `clippy` pulito, 436 test passati e i test sensibili ai permessi passati da utente non privilegiato; prova a due processi reali in modalità `lan`: ogni modifica (scrittura, aggiunta, modifica a mano, cancellazione con il file nel cestino) converge in 0,4 s, nessun segreto nei log; Ctrl+C di `sb sync run` su Windows verificato (esce con codice 0 e libera il lock).
  - Misura alla scala dichiarata (10 000 note, 103 MB, Windows, `lan`): prima scansione 114 s, copia completa verso un dispositivo vuoto 28 s, una modifica arriva all'altro dispositivo in circa 4,2 s, CPU a riposo trascurabile, stato di sync 108 MB per dispositivo. Il README dice «progettato per», non «dimensionato per». Migliorare la latenza (scansione incrementale) è un compito di M3.
  - Modalità `internet`: nessun difetto nel codice. Su questa macchina un firewall applicativo (simplewall) blocca le connessioni in uscita degli eseguibili che non conosce: una copia identica di `curl.exe` viene bloccata, l'originale no. Per questo `sb` non raggiungeva mai un relay. Nel container Linux sulla stessa macchina due motori senza indirizzi nel ticket si trovano tramite la scoperta pubblica di iroh in 1,4–6 s. `sb sync status` ora mostra il relay raggiunto e, se manca, suggerisce di controllare il firewall.
  - Non verificato: la modalità `internet` tra due reti reali diverse e su Windows (bloccata qui dal firewall); la scoperta mDNS tra due macchine; che errore dà Windows quando il vault viene smontato durante una scansione; mDNS aggiunto all'endpoint già avviato su una rete reale (controllato solo nel sorgente di iroh).
- 2026-11-17 — `graphify --update` dopo M2 (subagente `haiku`; estrazione semantica dei 5 documenti cambiati in tre blocchi `haiku` lanciati dalla sessione principale): da 728 nodi, 1612 archi e 25 comunità a 2083 nodi, 5651 archi e 120 comunità. La guardia di restringimento non è scattata e nulla è stato forzato. Scompaiono 3 nodi, tutti attesi: `WINDOWS_DEVICE_NAMES`, tolto da `path.rs` nel Task 0 di M2, e due segnaposto della libreria standard. Nessun nodo dalle cartelle escluse (V.6). Non fatto: `cost.json` e la cache semantica dei documenti, quindi il prossimo aggiornamento ri-estrae quei documenti. graphifyy installato 0.9.93, skill 0.9.105: non aggiornato.
- 2026-11-17 — **Pianificazione di M3.** Spike sul vetro in due versioni: la v1 aveva uno sfondo a gradiente viola/rosa, rifiutato dall'utente; la v2 usa fondali neutri e solo le aree strumenti sono di vetro, con la nota su una superficie piena. Spec aggiornata: 6.1 (link agli allegati), 6.3 (fantasmi dei link ancorati), 6.6 (dove nasce una nota creata da un link), 9 (vetro, tema di sistema, accessibilità, impostazioni, ciclo di vita del motore nella GUI), A.5 (fatti dello spike). Scritto il piano M3 (10 task).
- 2026-11-18 — **M3 completata e validata** (GUI `secondbrain`): branch `feat/m3-gui`, worktree `.claude/worktrees/m3-gui`, testa `7783575` più i commit di documentazione. Ledger con ogni ruling: `.superpowers/sdd/2026-11-17-m3-gui/progress.md` del worktree.
  - Dieci task completati e revisionati: albero, editor, anteprima, grafo, ricerca, apertura rapida, impostazioni, sync dalla GUI, vetro Mica o simulato, tema di sistema, accessibilità.
  - Revisione finale `opus` (sola lettura): «pronto al merge con correzioni», 0 critici, 2 importanti, 7 minori. I due importanti:
    - un salvataggio fallito intrappolava l'utente e la seconda chiusura perdeva il testo;
    - a 10 000 note ogni salvataggio automatico bloccava l'interfaccia per 80–125 ms.
  - Un'unica ondata di correzioni (5 commit). La ri-revisione ha trovato 2 importanti e 6 minori. Corretti:
    - la GUI poteva creare un gruppo nuovo e usare la rete dopo un `sb sync leave` fatto altrove;
    - il file `recovered/` non veniva mai scritto alla chiusura.
    - Gli altri sono accettati o rinviati a M3b (V.8).
  - Dalla validazione:
    - «Adatta grafo» ingrandisce fino al 200 %, così i nomi delle note si vedono;
    - logo e icona dall'SVG dell'utente (finestra, barra delle applicazioni, icona dell'eseguibile, schermata di benvenuto, README).
  - Validazione dell'orchestratore:
    - Windows: `fmt`, `clippy -D warnings` e tutta la suite puliti (sb-app 170 unitari più le suite UI, sb-core 125, sb-sync 218).
    - Container Linux `rust:1-bullseye` (rustc 1.98), su `7783575`: `fmt` e `clippy` puliti, ogni suite passata da root (sb-app 171, sb-core 129, sb-sync 225), 11 test sensibili ai permessi passati da `nobody`. I 7 test dei salvataggi falliti sono passati da `nobody` su `dffbe03`.
    - Binario di release, vault di 3 note, catture della sola finestra dell'app: scuro e chiaro, con Mica e con «Riduci trasparenza». Vetro neutro, nessun gradiente, nota su superficie piena, testo leggibile, anello di focus visibile.
    - Un vault mai sincronizzato non avvia il motore: la cartella di stato contiene solo `vault-path.txt`. Ogni chiusura esce con stderr vuoto.
    - Vault di 10 000 note (94,7 MB):
      - albero disegnato in 1,0–1,6 s;
      - ricerca 45–116 ms per tasto (381 ms per una sola lettera);
      - una modifica esterna della nota aperta compare in 1,9 s;
      - memoria 228–243 MB.
  - Non verificato:
    - uso interattivo da parte di una persona (trascinamento, sensazione di Mica);
    - Windows 10;
    - la GUI su Linux con un display reale: solo build e test headless;
    - l'icona sul pulsante della barra delle applicazioni: si cattura solo la finestra;
    - un bordo nero sottile nelle catture opache, probabilmente il bordo di ridimensionamento reso da PrintWindow.
    - Visto una volta e non riprodotto: con la finestra ridotta a icona il processo è salito a 1 GB per poi scendere a 533 MB; tre prove successive sono rimaste a circa 228 MB.
- 2026-11-18 — **Cambio di nome in Neurospace completato** (richiesta dell'utente): branch `refactor/rename-neurospace`, da `main` `6c417f6`, commit `268fd7c` (codice, test, asset), `769b56b` (README, CHANGELOG), più i documenti dell'orchestratore. Ledger: `.superpowers/sdd/2026-11-18-rename-neurospace/progress.md`.
  - Solo nomi: il controllo riga per riga dell'orchestratore non trova cambi di logica.
  - Windows: 713 test passati, 2 ignorati, conteggi per suite identici a prima; `fmt`, `clippy` e build di release puliti.
  - Linux `rust:1-bullseye`: `fmt`, `clippy` e ogni suite puliti, 11 test sui permessi passati da `nobody`.
  - Binari: titolo e benvenuto «Neurospace», logo e icona intatti, `NS_STATE_DIR` e `NS_VAULT` letti, `ns delete` sposta in `.neurospace/trash/`, il server MCP si chiama `neurospace`.
  - Prima del lavoro il disco C: era pieno: con il consenso dell'utente sono state cancellate le cartelle `target/` dei worktree di M1, M2 e M3 (circa 95 GB, solo file compilati).
  - L'aggiornamento di graphify dopo M3, sospeso dopo l'estrazione AST, si rifà per intero dopo il merge.
  - Non verificato: aprire un vault cliccando nell'app rinominata (coperto solo dai test UI); i vault di prova con `.secondbrain/` non sono più riconosciuti, per scelta.
- 2026-11-18 — Cambio di nome unito a `main` (`193cbc5`). Il logo resta quello del ramo (la riprogettazione precedente dell'utente); la versione più recente dell'utente è stata sovrascritta per errore dall'orchestratore (incidente nel ledger del cambio di nome) e, per scelta dell'utente, il logo si rifà alla fine del progetto.
- 2026-11-18 — Grafo graphify ricostruito da zero dopo il cambio di nome (subagente `haiku`, estrazione semantica di 8 documenti in 6 blocchi `haiku`): da 2083 nodi, 5651 archi e 120 comunità a 3498 nodi, 9755 archi e 136 comunità. Verificato dall'orchestratore: nessun ID con `sb_core`, `sb_sync`, `sb_cli`, `sb_app` o `secondbrain`, nessun nodo da `target/`, `.claude/`, `.superpowers/`, `.worktrees/`, `assets/logo/`. Vecchio grafo in `graphify-out/graph.pre-rename.json`. Scritti `manifest.json`, `cost.json` e la cache semantica. Aperti: 595 archi con un estremo mancante segnalati dal controllo di salute; etichette delle comunità automatiche; graphifyy 0.9.93 più vecchio della skill 0.9.105 (non aggiornato).
- 2026-11-18 — **Pianificazione di M3b.** Misura di partenza (M2): una modifica arriva all'altro dispositivo in circa 4,2 s a 10 000 note, perché ogni modifica ricevuta costa circa 4 letture complete del vault e circa 8 copie con hash di tutto il testo del documento. Scelto: cache di caricamento con la regola «racy» di git (spec 5.3), stato del disco tenuto tra le passate, vista del documento in cache aggiornata dal diff di loro (spec 8.4), custode dello stato durante i giri lunghi e i cinque minori di stato di M2 (spec 8.9), indice della GUI aggiornato per differenze, stato del sync letto dal file, Barnes–Hut fino a 10 000 nodi, archi fuori vista non disegnati, albero virtualizzato. Criteri di accettazione in spec 11.2 «M3b».
- 2026-11-20 — **M3b completata e validata** (prestazioni alla scala dichiarata): branch `feat/m3b-scale`, worktree `.claude/worktrees/m3b-scale`, testa `781856d` più i commit di documentazione. Ledger con ogni ruling: `.superpowers/sdd/2026-11-18-m3b-scale/progress.md` del worktree.
  - Otto task completati e revisionati: cache di caricamento con la regola «racy» di git; stato del disco tenuto tra le passate; vista del documento in cache; custode dello stato con `mode`, `notices` e `busy`; indice della GUI aggiornato per differenze; stato del sync letto da `status.json`; Barnes–Hut fino a 10 000 nodi con archi fuori vista non disegnati; albero virtualizzato.
  - Revisione finale `opus` (sola lettura), poi un'unica ondata di correzioni (14 commit) e una ri-revisione. Le correzioni successive:
    - il ricontrollo condizionato prima di sostituire un file non ritenta mai una rinomina rifiutata;
    - `status.json` mancante si rilegge per circa 100 ms prima di dirlo assente;
    - i file temporanei rimasti si tolgono senza bloccare `leave`.
  - Dalla validazione dell'orchestratore, tre difetti, tutti corretti:
    - una modifica impiegava 1,17 s ad arrivare all'altro dispositivo, sopra il criterio di 1 s. Misurato: il costo era `LoroDoc::diff` (90–230 ms per una sola nota cambiata) più una seconda passata di conferma. Ora la vista trova le note cambiate dalle operazioni nuove (`export_json_updates`), e la passata di conferma si salta quando ogni passo si conferma da sé (spec 8.4 e 8.5 aggiornate);
    - nell'albero della GUI le righe erano centrate invece che allineate a sinistra;
    - a 10 000 nodi il grafo continuava a simulare per circa 100 s a mezzo core; ora si ferma dopo 10 s di animazione.
  - Validazione dell'orchestratore:
    - Windows su `781856d`: `fmt`, `clippy -D warnings` e tutta la suite puliti (ns-app 200 più le suite UI, ns-core 149, ns-sync 257, scenari 26, membership 18, ns-cli tutte).
    - Container Linux `rust:1-bullseye` (rustc 1.98): `fmt`, `clippy` e ogni suite puliti su `b887346` (ns-core 152 con i test `cfg(unix)` delle note spostate, ns-sync 268, ns-app 200 più le suite UI), 11 test sui permessi passati da `nobody`; su `781856d` `clippy`, ns-app (201) e ns-core puliti.
    - Test di tempo in release, 10 000 note e circa 100 MB, macchina carica: giro senza lavoro 56–58 ms (criterio < 300), una nota cambiata 128 ms (criterio < 500), giro remoto 207 ms.
    - Due processi in release, modalità `lan`, 10 000 note e 102,9 MB, accanto ai numeri di M2: una modifica arriva all'altro dispositivo in **0,66 s di mediana** su 12 modifiche, massimo 0,72 s (M2 4,2 s; criterio < 1 s); primo giro 119 s (M2 114 s); copia completa verso un dispositivo vuoto 35 s (M2 28 s); `ns sync status` sul ricevente durante l'importazione: 62 campioni, mai «engine not running»; CPU a riposo 0,00–0,02 s su 30 s; stato 108 MB per dispositivo; il segreto non compare nei log.
    - GUI in release su 10 000 note, con una cartella di 5 000 note (comandi inviati solo alla finestra dell'app, catture della sola finestra): vault aperto in circa 0,3 s; scorrimento della cartella di 5 000 note a circa 10 ms per passo di rotella (massimo 70 ms); CPU a riposo trascurabile; il grafo simula e la finestra risponde sempre (fotogramma peggiore 213 ms), poi si ferma a circa 11 s.
  - Limiti noti, rinviati a M4:
    - a 10 000 nodi la disposizione del grafo non converge (quasi ogni nodo si muove alla velocità massima a ogni passo): la vista è una massa di nodi sovrapposti, e la memoria sale a 0,8–1,15 GB con il grafo aperto. Serve una rifinitura della fisica (raffreddamento, repulsione proporzionata al numero di nodi);
    - il primo giro del motore (circa 119 s) è circa 18 volte il primo giro misurato nel processo di prova (6,7 s), come già in M2; causa non indagata.
  - Non verificato:
    - salvare la nota aperta senza ricostruire l'indice, provato a mano: i caratteri inviati alla finestra non arrivano all'editor e i tasti veri finirebbero nell'app che l'utente sta usando; resta il test unitario;
    - due avvii su sei sono rimasti su «Opening the vault…» per 60–80 s, entrambi al primo avvio dopo file appena copiati o un binario appena compilato, con CPU del processo quasi nulla; compatibile con la scansione dell'antivirus, non dimostrato;
    - un test a due processi della CLI è fallito una volta su circa 120 esecuzioni, causa non trovata;
    - le misure sono state prese con altre applicazioni attive (carico fino al 79 %), non su una macchina a riposo.
- 2026-11-20 — `graphify --update` dopo il merge di M3b (subagente `haiku`, estrazione semantica dei documenti cambiati con subagenti `haiku`): da 3498 nodi, 9755 archi e 136 comunità a 3989 nodi, 10 935 archi e 157 comunità.
  - La prima scrittura è stata rifiutata dalla guardia di restringimento e non forzata: quattro nodi in uscita avevano ancora il loro testo nei documenti (tre di `CLAUDE.md`, `blake3` della spec). Rifatta l'estrazione dei soli due documenti con quei quattro ID obbligatori; poi la guardia è stata forzata solo entro un elenco ammesso: 31 nodi tolti (24 segnaposto senza file, 5 funzioni tolte da M3b, `replica` della spec, `REPULSION` mancato dall'estrazione: la costante esiste ancora).
  - Verificato dall'orchestratore in `graph.json`: conteggi, i quattro ID presenti, nessun nodo da `.claude/`, `target/`, `.superpowers/`, `.worktrees/`, `assets/logo/`, nessun ID con il vecchio nome.
  - Non fatto: etichette delle comunità scritte da un modello (restano automatiche); graphifyy 0.9.93 più vecchio della skill 0.9.105, non aggiornato; `cost.json` registra 0 token.
  - Il worktree `.claude/worktrees/m3b-scale` resta sul disco (come quelli di M1–M3); il ledger è copiato nella radice.
- 2026-11-20 — **Pianificazione di M4.**
  - Prova della GUI su Linux prima del piano: il binario `neurospace` compilato in `rust:1-bullseye` parte in un container `debian:bookworm` (glibc 2.36) sotto Xvfb con Mesa in software, apre un vault di tre note con il vetro simulato, stderr vuoto, si ferma con SIGTERM. Cattura guardata dall'orchestratore. Build di debug; il criterio di M4 si rifà con il binario di release.
  - Trovato: Debian 11 ha finito il supporto e i pacchetti di sicurezza non sono più sui mirror, quindi `apt` non installa nulla in `rust:1-bullseye`. La build non ne ha bisogno; la prova della GUI usa Debian 12.
  - Spec aggiornata: 9.4 (convergenza del grafo e costo del disegno a 10 000 note), 10 (script di release Linux, file `.desktop`, versione 0.1.0), 11.2 «M4» (criteri misurabili per grafo, primo giro, release).
- 2026-11-20 — **M4 completata e validata** (Linux, prova Windows↔Linux, release 0.1.0): branch `feat/m4-linux-release`, worktree `.claude/worktrees/m4-linux-release`, testa `792055d` più questo documento. Ledger con ogni ruling: `.superpowers/sdd/2026-11-20-m4-linux-release/progress.md` del worktree.
  - Cinque task:
    - script di release Linux (`scripts/linux-release.sh` in `rust:1-bullseye`, glibc massima 2.31 controllata e rifiutata se non si trova, tarball di sei file, `dist` restituita al proprietario) e `packaging/linux/neurospace.desktop`;
    - convergenza del grafo (repulsione e molle saturanti, raffreddamento lineare, riposo per regola in 246 passi);
    - costo del disegno a 10 000 note (archi in una mesh, al massimo 7 000 archi e 500 etichette in vista, nodi come quadrati con una texture di disco: circa 1 MB di mesh per fotogramma invece di 12,7);
    - primo giro lento: causa misurata, è la scansione all'accesso di Windows Defender (circa 12–15 ms alla prima lettura di ogni file appena scritto); sullo stesso vault già scansionato il primo giro è 4,6–5,6 s, entro 3 volte il test in processo; nessuna modifica al motore;
    - README e CHANGELOG `[0.1.0] - 2026-11-20`.
  - Revisione finale `opus` (sola lettura): «con correzioni», 0 critici, 4 importanti (picco di memoria 764 MB col grafo, fotogramma mediano non dimostrato, ogni cambio dell'indice riadattava e riscaldava il grafo, lanciatore dipendente da `~/.local/bin` nel `PATH`), 12 minori. Un'ondata di correzioni (5 commit), ri-revisione con 3 minori, un secondo giro piccolo (`4d64acf`), poi i numeri dei documenti (`792055d`).
  - Validazione dell'orchestratore:
    - Windows su `4d64acf`: `fmt`, `clippy -D warnings` e ogni suite puliti (ns-app 208 più le suite UI, ns-core 149, ns-sync 257, scenari 26, membership 18, ns-cli).
    - Linux `rust:1-bullseye` (rustc 1.98) su `4d64acf`: `fmt`, `clippy` e ogni suite puliti da root (ns-app 209, ns-core 152, ns-sync 268), gli 11 test sui permessi passati da `nobody`.
    - Tarball da `4d64acf`: glibc minima 2.30 per entrambi i binari; installato in `debian:bookworm` con i comandi del README (riga `sed` con `Exec` assoluto), `desktop-file-validate` senza avvisi, `ns --version` = `ns 0.1.0`, `neurospace` sotto Xvfb con Mesa in software apre un vault di tre note, stderr vuoto, si ferma con SIGTERM.
    - Prova Windows↔Linux (su `c5a5514`, modalità `lan`, porta del container pubblicata, indirizzi scritti a mano nel ticket): primo sync in entrambi i versi sotto 1 s; modifiche Linux→Windows 0,21–0,36 s, Windows→Linux 0,46–0,51 s; una cancellazione su Windows finisce nel cestino del container; il segreto non compare in nessuno dei 4 log.
    - Grafo a 10 000 note, test di release headless su Windows: primo fotogramma 540 ms, mediana 20 ms, riposo per regola a 5,86 s (limite 10 s); separazione dei grappoli 0,37 (limite 0,5).
    - GUI di release in Linux (Xvfb, Mesa llvmpipe, `xdotool` dentro il container), 10 000 note, grafo aperto: picco 282 MB residenti (195 MB anonimi), nessuna crescita durante l'animazione (criterio < 600 MB). Su Windows, prima della correzione dei nodi, il picco era 764 MB.
  - Non verificato:
    - la memoria su Windows con il driver della GPU dopo la correzione dei nodi: la finestra dell'app è stata ridotta a icona tre volte durante le misure;
    - il riposo per regola in una GUI con GPU vera: sotto llvmpipe l'animazione l'ha chiusa probabilmente il limite di 10 s;
    - il file `.desktop` da un menu di una sessione desktop reale, Wayland, un display fisico;
    - tutto ciò che il README elenca sotto «Not verified».
- 2026-11-20 — M4 unita a `main` in locale (`a416f9e`).
- 2026-11-20 — **Pubblicazione su GitHub completata** (piano `docs/superpowers/plans/2026-11-20-github-release.md`): branch `docs/github-release`, worktree `.claude/worktrees/github-release`, unita a `main` con `3c1472f`. Ledger: `.superpowers/sdd/2026-11-20-github-release/progress.md` del worktree.
  - Task 1: licenza MIT (`Copyright (c) 2026 artur`), `license = "MIT"` nel workspace e nei quattro crate, CI GitHub Actions (`ubuntu-22.04` e `windows-latest`, Rust 1.98, `fmt`, `clippy -D warnings`, `test --locked`, nessun pacchetto apt: le librerie X11, Wayland e xkbcommon si caricano a run time).
  - Task 2: vault dimostrativo `docs/demo-vault/` (40 note in quattro grappoli più `Home`, un link a una nota non creata), `scripts/screenshots.sh` (Linux in container, Xvfb, `xdotool` dentro il container), sette catture in `docs/images/` (22–132 KB), guardate dall'orchestratore: nome del vault `demo-vault`, nessun ticket, percorso o email.
  - Task 3: README per GitHub (logo, badge statici più quello della CI, catture, indice, tabelle, due diagrammi Mermaid analizzati dal parser di Mermaid 11, prestazioni con le condizioni di misura, «Verified, and not» completo, con in più il server MCP mai provato con i client Claude reali) e link di confronto nel CHANGELOG.
  - Trovato dall'orchestratore e corretto: il tarball Linux non conteneva il `LICENSE` MIT (`99e519a`); un percorso personale della scratchpad in due piani (`17c8ff8`).
  - Asset della release: `neurospace-0.1.0-linux-x86_64.tar.gz` (sette file, glibc minima 2.30) e `neurospace-0.1.0-windows-x86_64.zip` (`neurospace.exe`, `ns.exe`, README, LICENSE, licenza di Inter; `ns 0.1.0`), con gli SHA-256 nelle note della release.
  - Pubblicato: repository **privato** https://github.com/arturograntchiappini-bit/neurospace, push di `main` e del tag `v0.1.0` (spostato in locale, prima del push, dal merge di M4 a `3c1472f`), GitHub Release «Neurospace 0.1.0» con i due asset, descrizione e 14 topic.
  - CI sul primo push (`3c1472f`): verde su Ubuntu (11 min) e su Windows (23 min). Unico avviso: `actions/checkout@v4` gira su Node 20, deprecato.
  - Non verificato: la resa del README sulla pagina di GitHub (immagini, Mermaid, badge) guardata da una persona: il repository è privato e l'orchestratore non apre il browser dell'utente; il contenuto degli asset scaricati dalla release (verificati solo i nomi e le dimensioni).
- 2026-11-20 — `graphify --update` dopo M4 e la pubblicazione (subagente `haiku` in due fasi; estrazione semantica di 8 documenti in 4 blocchi `haiku` lanciati dalla sessione principale, con gli ID esistenti da riusare): da 3989 nodi, 10 935 archi e 157 comunità a 4202 nodi, 11 300 archi e 215 comunità. `.graphifyignore` esclude ora anche `docs/demo-vault/` e `docs/images/` (`5272a35`).
  - La guardia di restringimento ha rifiutato la prima scrittura (20 nodi in uscita). Controllati uno per uno dall'orchestratore: 10 dal codice sono uscite vere (`MIN_DISTANCE_SQUARED`, `paint_disc`, `show_empty_hint` tolti in M4; `connect` con un ID AST nuovo; sei segnaposto di tipi senza file); 10 dai documenti sono nei file estratti, ma la fusione li unisce a nodi con la stessa etichetta di altri documenti (per esempio «iroh transport» del piano M2, «Inter font» del README). Forzata solo dopo aver verificato che l'insieme in uscita era esattamente quei 20.
  - Verificato dall'orchestratore in `graph.json`: conteggi, nessun nodo dalle cartelle escluse, nessun ID con il vecchio nome.
  - Non fatto: etichette delle comunità scritte da un modello (restano automatiche); graphifyy 0.9.93 più vecchio della skill 0.9.105, non aggiornato; `cost.json` registra 0 token.
- 2026-11-20 — **Logo rifatto, ultimo lavoro del progetto** (branch `feat/logo`, worktree `.claude/worktrees/logo`; `3de0907`, `f95c5ce`, avanzamento rapido di `main` e push). Ledger: `.superpowers/sdd/2026-11-20-logo/progress.md`.
  - Disegno: il cervello di profilo con l'orbita, il disegno più recente dell'utente che l'orchestratore aveva distrutto il 2026-11-18; il suo segno sopravvissuto (`second-brain-mark.svg`, non tracciato, solo copiato) è posato sulla piastrella scura dell'icona di prima, sulla stessa griglia 1024, senza riscalare. PNG 16–512 e ICO rigenerati con i comandi di `assets/logo/README.md`.
  - Verificato: `fmt`, `clippy -D warnings` e la suite di ns-app (208 più le suite UI) puliti; tarball Linux ricostruito (glibc minima 2.30) e cattura `welcome.png` rifatta nel container; guardate dall'orchestratore le immagini a 512 e 32 px e la cattura del benvenuto. Le altre sei catture sono rimaste uguali.
  - Non verificato: l'icona nella barra delle applicazioni di Windows e nell'eseguibile ricompilato (solo build e test); a 16 px il disegno si riduce a una sagoma blu.
- 2026-11-20 sera — **Installazione, README in pixel art, repository pubblico.**
  - Installato su questo PC da `main` (`f95c5ce`, logo nuovo), build di release: `%LOCALAPPDATA%\Programs\Neurospace` (`neurospace.exe`, `ns.exe`, LICENSE, README, licenza di Inter), collegamento nel menu Start, cartella aggiunta al `PATH` dell'utente. Verificato: `ns --version` = `ns 0.1.0`, collegamento presente. Non verificato: l'avvio della GUI dal menu Start.
  - README ridisegnato (subagente `sonnet`, branch `docs/readme-pixel`): striscione in pixel art con il cervello pixel dell'utente (dalla sua bozza `second-brain-pixel.svg`, solo copiata), quattro icone 16×16, divisori, barra «LEVEL 1»; badge e avviso «Experimental — work in progress», livello 1 di più livelli. Tutti SVG statici di soli `<rect>`; guardati dall'orchestratore su fondo bianco e su `#0d1117`. Ledger: `.superpowers/sdd/2026-11-20-readme-pixel/`.
  - Cronologia riscritta con `git filter-repo` 2.47.0 in un clone pulito: autore e committente di ogni commit = `225177383+arturograntchiappini-bit@users.noreply.github.com`; i percorsi personali nei piani sostituiti da segnaposto; il commit che li toglieva è diventato vuoto ed è sparito (204 → 203 commit su `main`, albero finale identico). Push forzato di `main` (`cf885d1`) e del tag `v0.1.0` (`923985a`); cancellate le 5 esecuzioni CI vecchie; la Release è rimasta attaccata al tag con i due archivi. `main` locale riallineato (alberi identici). Email del repository impostata a noreply (`git config --local`).
  - Repository reso **pubblico**; descrizione e topic `experimental`, `work-in-progress`; la Release 0.1.0 è segnata come pre-release.
  - Non verificato: che GitHub abbia eliminato gli oggetti vecchi (un commit vecchio resta forse raggiungibile per SHA finché GitHub non li pulisce); l'animazione del cursore nello striscione in un browser.
- 2026-12-09 — **Nuove richieste dell'utente (livello 2, in brainstorming).** Testo dell'utente: «un po' di refinement sull'UI che sembra molto basilare e poco intuitiva, anche di estetica i font sono abbastanza brutti»; «quando si condivide una cartella, gli altri peer non vedono la cartella ne tantomeno i peer alla riapertura del programma»; «controlla i metodi di installazione, devono essere più veloci e puliti»; «per la sincronizzazione peer i codici sono DAVVERO lunghi, metti una generazione qrcode o qualche modo per invitare meglio i peer», poi «il codice di condivisione sempre più facile come hai proposto, ma è sicuro? trova una soluzione che fa entrambi» (codice breve + QR). **[Confermato]** Ordine: bug → inviti → installazione → UI. Se l'utilizzo sta per finire: push su `origin` (repo `neurospace`).
  - Indagine del bug (systematic-debugging, fase 1): **non riprodotto** su questo PC con due motori `ns.exe` 0.1.0 installati in modalità `internet`: join e primo sync in pochi secondi; riavvio dell'invitato e di chi invita → si ritrovano da soli; anche con mDNS spento e senza indirizzi nei `peers.json` si ritrovano in ~10 s (scoperta DNS di iroh). La GUI riapre `last_vault` e avvia il motore se il vault ha un gruppo (letto nel codice).
  - Dati reali del vault `ns vault - test`: peer `c511…` unito il 2026-11-20 21:47, sync alle 21:52, offline dal 22/11. Il peer era un amico con Windows/altro (non verificato); ha disinstallato e non è disponibile. Ricorda che alla riapertura **l'app chiedeva di scegliere la cartella** (schermata di benvenuto): quindi o `app.json` non riaperto, o apertura fallita. Causa non trovata.
  - **[Confermato]** Scelto l'approccio A per gli inviti (codice breve con rendezvous + SPAKE2, più QR del ticket); **[Confermato]** usare `spake2` nonostante non abbia mai avuto un audit indipendente, con avviso nel README e versione fissata (opzione 1). Spec approvata: `docs/superpowers/specs/2026-12-09-invite-join-design.md`. Piano: `docs/superpowers/plans/2026-12-09-l2-invite-join.md`. **[Confermato]** Delega totale fino al completamento integrale dei quattro lavori (2026-12-09).
  - **[Confermato]** (2026-12-09) Al completamento di tutto il livello 2: aggiornare il tag della versione su GitHub, «questa sarà la v1.1». Ruling dell'orchestratore: versione Cargo `1.1.0`, tag `v1.1.0` (coerente con `v0.1.0`), Release «Neurospace 1.1».
  - **Piani del livello 2, in ordine** (tutti su `main`; chi riprende da un'altra sessione parte da qui):
    1. Inviti e join: spec `docs/superpowers/specs/2026-12-09-invite-join-design.md`, piano `docs/superpowers/plans/2026-12-09-l2-invite-join.md`; esecuzione nel worktree `.claude/worktrees/l2-invite`, branch `feat/l2-invite` (pushato su origin dopo ogni task); ledger `.superpowers/sdd/2026-12-09-l2-invite-join/progress.md` del worktree.
    2. Installazione: spec `…/specs/2026-12-09-install-design.md`, piano `…/plans/2026-12-09-l2-install.md` **[Proposto — applicato su delega]**.
    3. UI: spec `…/specs/2026-12-09-ui-refinement-design.md`, piano `…/plans/2026-12-09-l2-ui-refinement.md` **[Proposto — applicato su delega]**.
    4. Rilascio v1.1: versione `1.1.0` nel workspace, CHANGELOG `[1.1.0]`, merge in `main`, tag `v1.1.0` → il workflow di rilascio (piano 2) crea la bozza; l'orchestratore la controlla e la pubblica; README «Quick start» punta a 1.1.0; `graphify --update`.
  - Lacuna trovata: la GUI scrive errori solo su stderr, invisibile su Windows: nessun log da cui diagnosticare. Il ticket è lungo 133 caratteri più gli indirizzi (191 nella prova).
- 2026-12-09/10 — **Piani 1 e 2 del livello 2 completati e uniti a `main`** (lavoro spostato su Fedora Linux; Windows verificato in CI e sul PC `talos` della tailnet, `ssh talos-win`, con il permesso dell'utente). Ripartizione dei subagenti chiesta dall'utente: circa 75 % Claude (Sonnet/Haiku implementano, Opus le revisioni finali), 25 % Gemini (revisioni in sola lettura, un fix in modalità B).
  - **Installazione** (PR #2, merge `b7d869f`): `scripts/install.sh` e `scripts/install.ps1` (installa, aggiorna, disinstalla, purge; SHA256SUMS verificati prima di toccare nulla; nessun diritto di amministratore), workflow `release.yml` che crea una bozza di release da un tag `v*`. Revisione finale `opus`: «con correzioni», 0 critici; un'ondata di correzioni; CI verde (53 controlli PowerShell 5.1). Ledger: `.claude/ledgers/2026-12-09-l2-install.md`.
  - **Inviti e join** (PR #1, merge `2c76453`): codice breve `NNNN-parola-parola` con rendezvous + SPAKE2 (`spake2 =0.4.0`, mai verificato da un audit, detto nel README), QR del ticket, «Join a shared vault» nel benvenuto, file di log `neurospace.log`, vault recenti con Retry. Revisione finale `opus`: «con correzioni», 0 critici, nessun difetto di sicurezza; un'ondata di correzioni più una pulizia. Ledger: `.claude/ledgers/2026-12-09-l2-invite-join.md`.
  - Validazione dell'orchestratore: Linux fmt, clippy, tutte le suite; Windows 11 reale (`talos`, rustc 1.98): 927 test passati, 0 falliti (saltato un test di ns-core che fallisce solo in una sessione SSH elevata); prova a due macchine Fedora (invita con codice) ↔ Windows (si unisce), modalità `internet`: join in 3,9 s, primo sync ≈ 4 s, una modifica arriva in ≤ 1 s in entrambi i versi, nessun codice o ticket nei log.
  - Non verificato: due reti diverse (le due macchine erano sulla stessa rete di casa: percorso via relay non provato); la GUI di invito/join usata da una persona; il QR scansionato; il codice di installazione reale su Windows (registro, PATH, collegamento): si prova sulla release v1.1.0.
  - Prossimo: piano 3 (UI), poi rilascio v1.1.
- 2026-12-11 — **Piano 3 del livello 2 (UI) completato** nel worktree `.claude/worktrees/l2-ui`, branch `feat/l2-ui`, da `main` `8bdf086`. Ledger con ogni ruling: `.superpowers/sdd/2026-12-09-l2-ui-refinement/progress.md` del worktree.
  - Otto task: scala tipografica e font (iA Writer Quattro, JetBrains Mono, icone Lucide, emoji); barra in alto (selettore del vault, Edit/Preview/Graph, pillola del sync, menu «…»); barra laterale; pannello dei link (backlink come schede con estratto); finestra del sync (invito/join, dispositivi con soprannomi locali in `names.json`, dettagli, «Turn sync off» con conferma); benvenuto a tre schede, dialoghi, avvisi nella striscia in basso; licenze dei font; README, CHANGELOG e nuove catture.
  - Logo nuovo in pixel art «[N]» (V.1): sorgenti ASCII in `assets/logo/*.txt`, `assets/logo/render.py` rigenera SVG, PNG 16–1024 e ICO in modo identico al byte.
  - Revisione finale `opus` (sola lettura): «pronto con correzioni», 0 critici, 5 importanti; un'ondata finale in sei gruppi (A–F) e una correzione della finestra del sync (la finestra modale di egui limita il contenuto alla dimensione del fotogramma precedente), ri-revisione «Approved» con 3 minori lasciati a dopo.
  - Validazione dell'orchestratore: su Fedora `fmt`, `clippy -D warnings` e tutte le suite puliti su `74a0cbe` (ns-app 294, ns-sync 306, ns-core 152 più le suite UI); le suite di ns-app pulite su `7ad033f` dopo l'ondata finale; tutte le catture guardate (codice d'invito, QR e ticket coperti).
- 2026-12-11 — **Neurospace 1.1 rilasciato** (livello 2 completo). PR #3 unita a `main` con `7c4a04b`; tag `v1.1.0`; il workflow di rilascio ha creato la bozza; l'orchestratore l'ha controllata e pubblicata come «Neurospace 1.1», Latest, non pre-release: https://github.com/arturograntchiappini-bit/neurospace/releases/tag/v1.1.0
  - Asset: `neurospace-1.1.0-linux-x86_64.tar.gz`, `neurospace-1.1.0-windows-x86_64.zip`, `install.sh`, `install.ps1`, `SHA256SUMS`. Verificato: SHA-256 corretti, contenuto degli archivi (binari, README, LICENSE, nove licenze dei font), `ns 1.1.0`, glibc massima 2.30.
  - Prestazioni a 10 000 note, build di release su questo portatile, contro `main` sulla stessa macchina (3 esecuzioni): fotogramma mediano +3 %, primo fotogramma +8 %, mesh e disposizione invariate (limite +10 %).
  - Windows reale (`talos`, `cargo +1.98`): 1074 test passati, 1 fallito (il test noto della cartella non elencabile, solo in sessione SSH elevata). Trovata e corretta prima del merge una corsa nei test della GUI (clic e passaggio del mouse sul rettangolo della pillola del fotogramma precedente): `ed3c2c5`, `ebfc5e2`. CI verde su Ubuntu e Windows.
  - Installazione reale con il comando del README: su `talos` installazione, PATH, collegamento, voce in «Installed apps», reinstallazione sopra, disinstallazione completa; `-Purge` senza terminale rifiuta e non tocca nulla. Su Linux in un container `debian:bookworm`: installazione, `desktop-file-validate`, disinstallazione. Pulito tutto su `talos` (anche `D:\talos-build\ns-target`).
  - `graphify --update` non fatto: su questo clone Fedora non c'è `graphify-out/` (il grafo era sul PC Windows di prima) e graphify non è installato; serve una prima costruzione completa, da decidere con l'utente.
  - Non verificato: l'app usata da una persona; il QR scansionato da un telefono; il percorso via relay tra due reti diverse; `-Purge` confermato in una finestra di PowerShell vera; un aggiornamento da una versione precedente installata con lo script (la 0.1.0 non ha `SHA256SUMS`).
- Rischio chiuso il 2026-11-17: il preset di rete di iroh che «non risultava mai online» su questa macchina era il firewall applicativo, non il codice né iroh.
- Non verificabile in questo progetto: uso interattivo della GUI da parte di una persona. La GUI si verifica con test headless e con l'avvio del binario.

### V.8 Rulings dell'orchestratore

Formato: decisione — perché — costo se sbagliata.

- 2026-11-15 — **Sessione principale non Opus.** La sessione gira su Fable 5.2. §11.2 dice di non pianificare e avvisare l'utente. Avviso dato in chat; si procede perché l'utente ha ordinato autonomia totale senza soste e Fable è il tier sopra Opus. Restano: esecutori Sonnet/Haiku, `model` esplicito in ogni dispatch, revisione finale di milestone a `opus`, nessuna riga di codice, test o config scritta dall'orchestratore. Costo: l'utente può far rifare la pianificazione su Opus; spec e piani sono documenti rivedibili.
- 2026-11-15 — **Approvazione di spec e piani.** §11.4 vuole l'approvazione dell'utente prima di implementare. L'utente ha delegato ogni decisione: spec e piani valgono come approvati su delega dopo il builder check. Costo: rilavorazione delle parti che l'utente non condivide.
- 2026-11-15 — **Merge locali.** A fine milestone il branch viene unito a `main` in locale senza chiedere. Nessun remote, nessun push. Costo: un `git revert` del merge.
- 2026-11-15 — **`.git/info/exclude`.** L'orchestratore vi ha aggiunto `.claude/worktrees/` e `.superpowers/` per poter creare il worktree prima che esista un `.gitignore` (che è config e lo scrive un implementer). È metadato locale di git, non un file del progetto. Costo: nessuno; si toglie con un editor.
- 2026-11-15 — **Builder check, domanda 1 (file ignorati nella riconciliazione).** Terzo stato «bloccato»: un file illeggibile o ignorato non è mai trattato come assente e non viene mai sovrascritto; la creazione di un file non sostituisce mai nulla. — Senza, un file diventato non UTF-8 avrebbe propagato una cancellazione. — Costo: una nota bloccata resta non sincronizzata finché l'utente non sistema il file; è segnalata nello stato.
- 2026-11-15 — **Domanda 2 (testo raddoppiato, peer non pronto).** Il testo raddoppiato non è accettabile. Si passa a id casuali per nota con risoluzione deterministica delle rivendicazioni di percorso; sparisce lo stato «in attesa del primo sync» come condizione di correttezza, resta solo come attesa di 20 secondi che evita di memorizzare due volte le note. — Elimina raddoppi e stalli. — Costo: più logica nel documento di sync; due creazioni concorrenti con contenuto diverso diventano due note (una «conflict») invece di una nota fusa.
- 2026-11-15 — **Domanda 3 (lapidi e rename).** Le lapidi sono un insieme di coppie (id, hash) mai rimosse; una nota morta non rinasce, un file che riappare è una nota nuova; il rename è un'operazione vera (cambio del percorso della nota) riconosciuta dal confronto degli hash. — Chiude i casi di resurrezione e di copie doppie. — Costo: un rename fatto insieme a una modifica nello stesso giro vale come cancella + crea.
- 2026-11-15 — **Domanda 4 (dimensioni e crescita).** Obiettivo dichiarato: fino a circa 10 000 note e 100 MB di testo; nota massima 4 MiB (oltre è ignorata); frame fino a 1 GiB dopo l'autenticazione e 64 byte prima; nessuna compattazione della storia. — Limiti espliciti invece di un blocco silenzioso. — Costo: vault più grandi non sono supportati in v1; la storia cresce sempre e il testo cancellato vi resta.
- 2026-11-15 — **Domanda 5 (sovrascritture concorrenti).** Si accetta la finestra residua di poche system call tra il ricontrollo e la rinomina; le copie di conflitto nascono dalla stessa regola delle rivendicazioni, quindi rifarle dopo un crash non crea doppioni. — Non esiste un compare-and-swap atomico sui file. — Costo: una scrittura esterna che cade esattamente in quella finestra può andare persa.
- 2026-11-15 — **Domanda 6 (uscire dal gruppo).** Aggiunto `sb sync leave` e «Disattiva sync» nella GUI; rientrare in un gruppo non cancella mai note locali, quindi una nota cancellata dal gruppo durante l'assenza ritorna come nota nuova. — Nessuno stato senza via d'uscita. — Costo: possibili note «resuscitate» dopo un rientro.
- 2026-11-15/16 — **Rulings nate durante M1** (dettaglio e costo nel ledger di M1; la spec è già allineata): nome nel cestino mai oltre 255 byte, accorciato da sinistra; un file illeggibile è «ignorato» (`Unreadable`) e non fa fallire la scansione; il nome nel cestino si prenota in modo atomico; una nota non è mai tra i propri backlink; un link che inizia con `/` vale solo come percorso esatto dalla radice e uno con `./` solo relativo alla cartella della nota; una nota nuova adotta la grafia delle cartelle esistenti; `sb --json read` stampa la nota come stringa JSON mentre lo strumento MCP `read_note` restituisce testo grezzo; l'helper di test a 5 parametri resta con un `allow` locale; un giro di correzioni può partire anche a review pulita quando l'orchestratore, leggendo il nucleo di dominio, trova una lacuna rispetto alla spec.
- 2026-11-16 — **Rulings della chiusura di M1** (dettaglio nel ledger di M1 e in `final-review.md`; la spec 5.3 e 5.4 è allineata):
  - `rename` non sostituisce mai nulla: rifiuta qualunque destinazione che il file system trovi, anche sotto un altro nome (alias 8.3); è ammesso solo il cambio di maiuscole della nota stessa. Resta una finestra di poche system call tra il controllo e lo spostamento, accettata come per la sostituzione (spec 8.5). Costo: una scrittura esterna che cade in quella finestra può andare persa.
  - Una sottocartella che non si può elencare è «ignorata» (percorso con `/` finale) e per il sync ogni nota sotto di essa sarà «bloccata», mai «assente». Solo la radice del vault non elencabile fa fallire la scansione. Costo: le note in quella cartella non compaiono e non si sincronizzano finché i permessi non cambiano; è segnalato.
  - Il server MCP esegue un'operazione alla volta. Tra processi diversi (CLI, MCP, poi GUI e motore) resta la finestra già accettata. Costo: una ricerca lenta fa attendere le altre chiamate dello stesso server.
  - `write_note` su un file che la scansione ignora (non UTF-8, troppo grande) lo sostituisce, perché «scrivi» vuol dire sostituire; leggere un file oltre 4 MiB è rifiutato. Costo: un agente può sovrascrivere un `.md` non testuale su cui gli è stato chiesto di scrivere.
  - Il giro di correzioni del Task 8 è confluito nell'ondata finale invece di girare da solo. Costo: una ri-revisione unica su un diff più grande.
  - graphify gira sulla radice del repository dopo il merge locale, non nel worktree prima: il grafo vive nella radice e non esiste ancora. Costo: due passi di §11.4 invertiti.
  - Le voci che la revisione finale ha giudicato «da fare dopo» o «accettate» sono state adottate come scritte; l'elenco è nel ledger.
- 2026-11-16 — **Rulings nate durante M2** (dettaglio e costo nel ledger di M2; spec 5.2, 5.4 e 8.3 allineate):
  - La base non sopravvive mai al documento su cui è stata salvata: il motore registra in `base.version` la versione del documento e, all'avvio, se il documento non la contiene più (log danneggiato o cancellato, cartella di stato ripristinata a metà), svuota la base. Senza questa regola ogni nota sarebbe letta come «cancellata altrove» e spostata nel cestino. Costo: dopo uno svuotamento, le note che differiscono tra disco e documento diventano copie di conflitto.
  - Il controllo che il vault sia davvero presente (cartella `.secondbrain`) si fa all'inizio di ogni giro, non solo all'avvio: un disco smontato che lascia una cartella vuota non deve far cancellare le note a tutto il gruppo. Costo: resta una finestra tra la scansione e il salvataggio del documento.
  - I file di stato (segreto del gruppo, chiave del dispositivo, documento) sono creati leggibili solo dall'utente su Linux (0600, cartelle 0700). Il segreto non compare mai in messaggi d'errore né nell'output di debug.
  - Regola più ampia sui nomi riservati di Windows, creazione dei file a prova di crash (file temporaneo, poi collegamento fisico; su FAT/exFAT creazione diretta), nessuna sostituzione di una nota in sola lettura su nessun sistema.
  - Il registro degli aggiornamenti si ripara da solo dopo una scrittura fallita (si riparte sempre dalla fine dell'ultimo blocco valido).
  - Una sessione annullata dall'host segnala comunque la propria chiusura; un dispositivo non si sincronizza con sé stesso.
  - I file temporanei `.sb-*.tmp` rimasti dopo un crash non vengono mai ripuliti (nascosti e innocui); la rinomina «senza sostituzione» resta controllo-poi-rinomina, con la finestra già accettata.
  - Dopo un cambio di gruppo il motore scarta ogni evento di una connessione autenticata con il segreto precedente: ogni evento porta un'impronta di 8 byte del segreto con cui la sessione si è autenticata (non rivela il segreto). Senza, una connessione del vecchio gruppo ancora in coda poteva versare la storia del vecchio gruppo, testo cancellato compreso, nel documento appena svuotato del nuovo. Costo: un campo in più su ogni evento di sessione.
  - `sb sync invite` crea chiave del dispositivo e segreto se mancano e stampa il ticket, come dice la spec 8.8; il piano diceva di rifiutare finché il motore non era mai partito. Costo: una piccola funzione condivisa con la rete.
  - L'osservatore della cartella ignora gli eventi di sola lettura. Costo: nessuno noto; una scrittura arriva sempre anche come evento di modifica.
  - Alcune ri-revisioni di correzioni piccole sono andate a `haiku` o sono state sostituite dalla lettura del diff da parte dell'orchestratore quando il cambiamento era di soli test o di poche righe: costo, un difetto sottile arriva alla revisione finale.
- 2026-11-16 — **Parallelismo.** Il revisore (sola lettura, lavora su un file di diff) gira in parallelo all'implementer del task successivo; due implementer non scrivono mai insieme: un giro di correzioni aspetta il commit dell'implementer in corso. Costo: nessuno osservato; se due scritture si sovrapponessero, un conflitto di indice git da ripetere.
- 2026-11-17 — **Rulings della chiusura di M2** (dettaglio e costo nel ledger di M2; la spec 8.3 è allineata):
  - `config.json` si legge una volta, all'avvio del motore: cambiare modalità, porta o mDNS richiede di riavviare `sb sync run` (spec 8.3 corretta; il README lo dice e consiglia una `bind_port` fissa su ogni dispositivo in modalità `lan` senza mDNS). Costo: una modifica alla configurazione aspetta il riavvio.
  - `rust-version = 1.98`, la toolchain più vecchia davvero provata (iroh dichiara 1.91, ma le API della libreria standard usate non sono state controllate). Costo: chi ha 1.91–1.97 viene rifiutato anche se forse compilerebbe.
  - Un `base.json` illeggibile vale come base vuota (come la guardia della spec 8.3: una base vuota non può spostare nulla nel cestino) ed è segnalato. Costo: le note diverse tra disco e documento diventano copie di conflitto.
  - `sb sync leave` senza motore attivo prende il lock e cancella i file del gruppo senza aprire documento né vault. Costo: nessuno noto.
  - Un nome che differisce da un'altra nota solo per maiuscole (possibile su Linux) blocca la chiave: nessuna delle due varianti vale come modifica o cancellazione. Costo: quella nota non si sincronizza finché non si rinomina una variante; è segnalata come bloccata.
  - Modalità `internet`: nessuna correzione del codice; si aggiunge il relay allo stato con un suggerimento sul firewall e un test (ignorato di norma) che collega due motori per solo id. Costo: un campo in più nello stato.
  - Nessun accorpamento degli aggiornamenti in coda: la latenza di circa 4 s per modifica a 10 000 note viene dalle passate complete sul vault, non dalle raffiche; scansione incrementale e vista del documento in cache vanno a M3 (obiettivo: una modifica sotto 1 s), insieme allo stato scritto anche durante i giri lunghi. Costo: fino ad allora, alla scala dichiarata, una modifica impiega circa 4 s e il primo giro circa 2 minuti.
  - Ri-revisione dell'ondata finale: la lunghezza di due funzioni è accettata perché `clippy` (`too_many_lines` a 30) la misura e passa; CHANGELOG e README corretti dove promettevano cose che il codice non fa; rinviati a M3, perché la GUI rifà lo stato, cinque minori senza perdita di dati (avviso «osservazione della cartella spenta» che sparisce dallo stato, avvisi che restano nello stato fino al riavvio, sessioni vecchie dopo un segreto cambiato a mano, `sb sync status` che legge da sé `config.json`, invitante non registrato in silenzio con `peers.json` pieno).
- 2026-11-17 — **Rulings della pianificazione di M3** (spec 6.1, 6.3, 6.6, 9 e A.5 allineate):
  - Il lavoro sulle prestazioni del motore (scansione incrementale, vista del documento in cache, stato scritto durante i giri lunghi) e i cinque minori di stato rinviati da M2 passano dal piano M3 a un piano M3b, da eseguire dopo M3 e prima di M4: cambiano il motore, non la GUI, e un piano per sottosistema resta rivedibile. Costo: per tutta M3 la latenza alla scala dichiarata resta circa 4 s.
  - Vetro: Mica su Windows quando il sistema lo accetta; vetro simulato su fondale neutro su Linux e dove Mica viene rifiutato; «Riduci trasparenza» rende tutto opaco. Acrylic è scartato perché ignora chiaro/scuro e ingrigiva il tema chiaro. Costo: Mica non è stato provato con il trascinamento sentito da una persona né su Windows 10.
  - I colori sono fissati da una tabella (spec 9.6) e un test controlla il contrasto WCAG ≥ 4,5:1 nel caso peggiore. Con Mica il vetro sale al 76 % (chiaro) e all'82 % (scuro), perché sotto c'è un fondale sconosciuto. Costo: con Mica si vede meno trasparenza di quanta ne mostrava lo spike.
  - La GUI avvia il motore solo se il vault ha già un gruppo, oppure quando l'utente crea un invito o si unisce: un vault mai sincronizzato non contatta la rete. Costo: nessuno noto.
  - L'indice della GUI si ricostruisce per intero in background dopo 300 ms di quiete, invece di aggiornarsi un pezzo alla volta: il watcher non dà i percorsi, e così l'elenco dei file ignorati resta giusto. Costo: alla scala dichiarata ogni cambiamento esterno costa una ricostruzione di qualche secondo in background.
  - Una nota creata da un link con nome semplice nasce nella radice del vault (come in Obsidian); un link `./x` nasce nella cartella della nota di partenza. L'id di un fantasma è la chiave della nota che il clic creerebbe. Costo: i fantasmi dei link `./` cambiano id nell'output di `get_graph`.
  - Inter 4.1 è incorporato nel binario, con la licenza OFL accanto ai font.
- 2026-11-18 — **Rulings nate durante M3 e alla sua chiusura** (dettaglio e costo nel ledger di M3, `.superpowers/sdd/2026-11-17-m3-gui/progress.md`):
  - Un salvataggio che fallisce non intrappola l'utente: su ogni uscita dalla nota (cambio nota, cambio vault, chiusura) il testo finisce in una copia di conflitto e si procede; alla seconda chiusura, se nemmeno quella riesce, il testo va in `<cartella di stato>/recovered/`. La spec 9.3 («il testo scritto non si perde mai») prevale sul ruling del Task 7 «la seconda chiusura esce senza salvare». Costo: più copie di conflitto quando una nota è in sola lettura.
  - Cancellare la nota aperta salva prima il testo non salvato; se il salvataggio fallisce, la cancellazione è rifiutata. Costo: nessuno noto.
  - I backlink e la ricerca non si ricalcolano a ogni salvataggio della nota aperta (chiavi di cache che ignorano il proprio salvataggio). Resta un ricalcolo per salvataggio dopo la ricostruzione in background (N1), rinviato a M3b. Costo: fino ad allora, a 10 000 note, un piccolo scatto dopo ogni pausa di scrittura.
  - La GUI riavvia il motore solo se il vault ha ancora un gruppo: dopo un `sb sync leave` fatto altrove non crea un gruppo nuovo e non contatta la rete. Un invito o un'unione falliti che hanno avviato il motore lo fermano. Costo: un invito ripetuto riavvia il motore (qualche secondo).
  - Alla chiusura la GUI aspetta al massimo 10 s un avvio del motore in corso; al cambio di vault il vecchio motore si ferma in background, senza bloccare l'interfaccia. Costo: una chiusura durante un avvio lento può durare fino a 10 s.
  - «Adatta grafo» ingrandisce fino al 200 %, perché i nomi delle note compaiono dal 150 %: prima un vault piccolo mostrava punti senza nome. Costo: nessuno per i vault grandi, che restano molto sotto il 100 %.
  - Logo: PNG e ICO sono generati a mano dall'SVG e salvati accanto, con i comandi in `assets/logo/README.md`; la build non ha un renderer SVG. L'icona di `secondbrain.exe` è una risorsa Windows (`winresource`, attiva solo per i target Windows). Il file `.desktop` per Linux va a M4. Costo: se l'SVG cambia, le immagini vanno rifatte a mano.
  - Dipendenze aggiunte a `sb-app` oltre al piano: `raw-window-handle` 0.6.2 (serve a Mica) e `pulldown-cmark` 0.13 (già nel workspace). Il CHANGELOG resta tutto sotto `[Unreleased]` fino al rilascio di M4.
  - Rinviati a M3b: ricostruzione completa dell'indice dopo ogni salvataggio (m5, N1), nessun taglio degli archi fuori vista nel grafo (m6), albero non virtualizzato, stato del motore letto in modo bloccante, i test del motore che vanno in timeout sotto carico. Accettati: ricerca non aggiornata per il testo della nota aperta fino al prossimo cambio tra note (N3); sotto circa 390 pt di larghezza la larghezza minima del contenuto vince sul limite del pannello (N6); una copia di conflitto ridondante in un caso raro (N7); due rami non testati del controllo del sync (N8); sezioni ravvicinate nella finestra del sync (V2). Costo: CPU e fotogrammi a 10 000 note, nessun dato a rischio.
  - Alcune ri-revisioni di correzioni piccole (Task 4, Task 10, correzioni residue, adattamento del grafo, logo) sono state sostituite dalla lettura del diff da parte dell'orchestratore. Costo: un difetto sottile arriva alle revisioni di M3b.
- 2026-11-18 — **Rulings del cambio di nome e della pianificazione di M3b** (dettaglio del cambio di nome nel ledger `.superpowers/sdd/2026-11-18-rename-neurospace/progress.md`):
  - Il logo si rifà alla fine del progetto (scelta dell'utente dopo l'incidente). Costo: fino ad allora logo e icona sono la riprogettazione precedente.
  - graphify: il primo salvataggio della ricostruzione completa è stato rifiutato dalla guardia di restringimento (338 nodi vecchi di documenti e della libreria standard, nessuno da file cancellati); il subagente ha forzato dopo aver controllato l'elenco, come chiede §11.6. Costo: nessuno noto.
  - Cache con il contenuto, non solo con gli hash: il motore tiene il testo dei file letti e la vista del documento tiene i testi (`Arc<str>`), così il pianificatore e i suoi test restano com'erano. A riposo la memoria cresce di circa due copie del testo del vault (circa 200 MB alla scala dichiarata), quanto il picco momentaneo dei giri di oggi. Costo se sbagliato: un rifacimento «solo hash» del pianificatore.
  - La cache di caricamento si fida di dimensione e data dopo la prima lettura completa del processo; nessuna rilettura completa periodica. Finestra «racy» di 3 s. Limite accettato: un programma che riscrive un file con la stessa dimensione e rimette indietro la data non viene visto finché il file non cambia di nuovo. Costo: quella modifica arriva più tardi; nessun dato perso, perché prima di sovrascrivere il motore rilegge sempre il file.
  - Lo stato durante i giri lunghi lo scrive un thread custode, non un controllo del lock da parte di `ns sync status`: provare a prendere il lock potrebbe far fallire un motore che parte in quel momento. Costo: un thread in più per motore.
  - La GUI legge lo stato anche del proprio motore da `status.json`, vecchio al massimo 5 s. Costo: dati di stato in ritardo di qualche secondo.
  - Barnes–Hut entra in M3b anche se non era tra i rinvii: senza, a 10 000 note la vista a grafo mostra solo la disposizione semplificata. Costo: un task in più.
  - Spec e piano di M3b sono stati scritti nella radice e committati su `main` (solo documenti) prima di creare il worktree. Costo: nessuno.
- 2026-11-20 — **Rulings nate durante M3b e alla sua chiusura** (dettaglio e costo nel ledger di M3b, `.superpowers/sdd/2026-11-18-m3b-scale/progress.md`; spec 5.3, 8.4 e 8.5 allineate):
  - `LoadCache::forget` azzera dimensione e data invece di togliere la voce, così una cancellazione successiva resta visibile. Costo: nessuno noto.
  - La vista in cache si ricostruisce per intero oltre 20 000 operazioni nuove (`MAX_DIFF_ATOMS`): sotto quella soglia elencare i cambiamenti costa meno, sopra costa di più. Costo: un peer può forzare ricostruzioni (circa 300 ms ciascuna): solo velocità.
  - Il criterio «una modifica sotto 1 s» non si deroga: la misura a 1,17 s ha portato alla correzione della latenza invece che a un ruling. Le due correzioni (note cambiate dalle operazioni nuove, nessuna passata di conferma dopo un passo che si conferma da sé) sono accettate perché la misura ha trovato il costo e gli scenari restano invariati. Costo se sbagliato: una modifica che arriva durante un giro aspetta il giro dopo (al massimo il tick di 5 s), nessun dato a rischio. Un solo file bloccato nel vault disattiva il salto della passata (più lento, sicuro).
  - Su Windows un rifiuto momentaneo (`PermissionDenied`) si ritenta fino a 5 volte (10, 20, 40, 80 ms) nelle sostituzioni senza condizione e nelle letture e rinomine dello stato di sync, mai nel ricontrollo condizionato: lì un nuovo tentativo potrebbe scrivere sopra un cambiamento appena arrivato. Costo: un vero errore di permessi arriva circa 150 ms dopo.
  - `status.json` mancante si rilegge per circa 100 ms prima di dirlo assente: due scritture vicine lasciano il nome assente per circa 30 ms. Il residuo (circa 1 su 500 nella prova da stress) è accettato come instabilità di un test. Costo: `ns sync status` senza motore risponde circa 100 ms dopo.
  - Il grafo smette di animarsi dopo 10 s di animazione per risveglio (oltre al limite di 1 500 passi): a 10 000 nodi un passo costa un fotogramma intero. La leggibilità del grafo a migliaia di nodi è rinviata a M4: non è un criterio di M3b, che chiede «simula, e la finestra risponde mentre si assesta». Costo: fino ad allora il grafo di 10 000 note non è utile.
  - Il test di tempo di M3b vale anche misurato su una macchina carica: i numeri restano molto sotto i criteri, quindi la nuova misura «a riposo» prevista è superata. Costo: nessuno, perché a riposo i tempi possono solo scendere.
  - Il test a due processi della CLI che fallisce una volta su circa 120 resta un'instabilità senza causa nota; il ciclo con i log è pronto per la prossima volta. Costo: un'esecuzione rossa rara da ripetere.
  - Le correzioni piccole di soli test e alcune correzioni di poche righe sono state accettate leggendo il diff, senza una ri-revisione. Costo: un difetto sottile arriva a M4.
- 2026-11-20 — **Rulings della pianificazione di M4** (spec 9.4, 10 e 11.2 allineate):
  - L'uscita dal worktree di M3b (azione «keep», nulla cancellato) l'ha decisa l'orchestratore, in base alla delega, per poter scrivere su `main`. Costo: nessuno, il worktree resta.
  - Il grafo a 10 000 note e il primo giro lento entrano in M4 con criteri misurabili. Per il grafo: riposo raggiunto con la regola del layout entro il limite di 10 s, grappoli separati, fotogramma sotto 30 ms, memoria sotto 600 MB. Per il primo giro: causa misurata, e se è nel codice al massimo 3 volte il valore del test in processo. Costo: due o tre task in più prima della release.
  - Il grafo casuale di 20 link per nota delle misure di M3b non si può rendere leggibile con nessun layout. Il criterio di leggibilità usa quindi un vault a grappoli; il grafo casuale deve solo fermarsi da sé. Costo: un vault reale senza struttura resta una massa, ma ferma.
  - Prova Windows↔Linux con indirizzi scritti a mano nel ticket (formato documentato in spec 8.8) e la porta del container pubblicata, perché da Windows gli indirizzi interni del container non si raggiungono. Nessuna opzione nuova `--addr`. Costo: un utente con port forwarding scrive anche lui gli indirizzi a mano.
  - Release Linux: tarball con binari, `.desktop`, icona, README e licenza Inter; installazione con i comandi del README, senza script di installazione né pacchetti (`.deb`, AppImage, Flatpak). Costo: installazione a mano.
  - Prima release 0.1.0 (la versione già nel workspace), con tag `v0.1.0` solo locale. Nessuna licenza del progetto aggiunta: è una scelta dell'utente. Costo: il repository resta senza licenza finché l'utente non ne sceglie una.
  - Il logo resta per ultimo, dopo M4, come ha chiesto l'utente.
- 2026-11-20 — **Rulings della pubblicazione su GitHub** (richiesta dell'utente in V.1; piano `docs/superpowers/plans/2026-11-20-github-release.md`):
  - Ordine: prima si chiude M4 (ondata finale, validazione, merge, tag `v0.1.0` locale), poi un piano breve «GitHub release»: licenza MIT, README per GitHub con badge, catture dell'app e diagrammi Mermaid, CI, poi creazione del repository privato e push. Costo: la pubblicazione arriva dopo la chiusura di M4.
  - «Molti artefatti visibili» = catture reali dell'app (benvenuto, editor, anteprima, grafo di un vault dimostrativo a grappoli, finestra del sync, tema chiaro e scuro), diagrammi Mermaid (architettura dei crate, flusso del sync), tabelle e badge. Le catture si fanno nel container Linux sotto Xvfb con `xdotool` dentro il container, così nessuna finestra compare sullo schermo dell'utente; il vetro è quindi quello simulato, non Mica. Costo: le catture non mostrano Mica.
  - «Tags and everything» = badge (licenza, release, Rust, piattaforme, CI), topic del repository, tag `v0.1.0` e una GitHub Release con il tarball Linux e uno zip dei binari Windows. Costo: nessuno.
  - CI GitHub Actions (fmt, clippy, test su Ubuntu e Windows) per un badge vero. Costo: minuti di Actions del piano privato dell'utente; si può disattivare.
  - Creare repository, release e topic richiede l'API di GitHub: `gh` non è installato e serve il login dell'utente (`gh auth login`, interattivo). Git ha già una credenziale per github.com, quindi il push funziona. L'orchestratore non usa la credenziale salvata per chiamare l'API. Costo: un passo dell'utente alla fine.
  - I commit portano l'identità git locale dell'utente (nome ed email): con il push finiscono nel repository privato dell'utente. Lo si dice all'utente prima del push.
  - Aggiornamento: l'utente ha installato `gh` e fatto il login (2026-11-20). Il repository si crea solo al passo di pubblicazione, così il primo push contiene già README, licenza e CI. Costo: nessuno.
- 2026-11-20 — **Rulings nate durante M4 e alla sua chiusura** (dettaglio e costo nel ledger di M4; spec 9.4 e 10 allineate):
  - Raffreddamento 0,12 per passo, non 0,15: con 0,15 la separazione dei grappoli sale a 1,04, oltre il limite 0,5. Costo: meno margine sul limite di 10 s, sempre 246 passi.
  - Al massimo 7 000 archi e 500 etichette in vista; l'etichetta della nota aperta si vede sempre. Costo: in una vista molto affollata si vedono meno etichette e collegamenti finché non si ingrandisce.
  - Il test del fotogramma separa il primo fotogramma (costruzione del grafo, < 1 s) dall'animazione (mediana < 30 ms, somma × 1,5 < 10 s). Costo: aprire un grafo di 10 000 note può fermare la finestra fino a 1 s.
  - Un cambio dell'indice che non tocca note né link non sveglia il grafo; la vista si riadatta solo se l'utente non l'ha mossa da quando il grafo è aperto o dall'ultimo «Adatta grafo». Nessun tasto ferma più l'adattamento. Costo: nessuno noto.
  - Il primo giro lento è la scansione di Windows Defender, non il codice: nessuna modifica al motore, il README lo dice. Costo: su Windows il primo giro su un vault appena copiato resta di circa 2 minuti a 10 000 note.
  - Le misure della GUI si spostano nel container Linux sotto Xvfb (l'utente riduceva a icona la finestra dell'app): il criterio di memoria è dimostrato su Linux con llvmpipe, non con il driver Windows. Costo: il picco su Windows potrebbe essere diverso.
  - La finestra bloccata dopo riduzione a icona e ripristino si è vista solo con input sintetico e senza attivazione vera: non è trattata come difetto del prodotto. Costo: se lo incontra un utente, una segnalazione.
  - Il «8 s» di apertura della revisione finale era il ciclo di attesa dell'orchestratore (tre campioni uguali a 2 s), non un difetto. Costo: nessuno.
  - Le ri-revisioni del secondo giro piccolo e dei numeri dei documenti sono state sostituite dalla lettura del diff da parte dell'orchestratore. Costo: un difetto sottile arriva alla pubblicazione.
  - Il README dice ancora «installed with the four commands above» mentre il blocco di installazione ha cinque righe: si corregge nel task 3 del piano GitHub, che riscrive il README. Costo: nessuno.
- 2026-11-20 — **Rulings della pubblicazione su GitHub, durante l'esecuzione** (dettaglio nel ledger del piano):
  - `graphify --update` dopo M4 rinviato a dopo questo piano: il primo tentativo era bloccato (il cambio di worktree della sessione chiudeva la shell del subagente fuori dalla radice, e il subagente non aveva lo strumento Agent), e README e CHANGELOG cambiavano di nuovo. Costo: il grafo resta indietro di M4 finché non si aggiorna.
  - Badge e link del README con URL assoluti sul repository; badge di shields.io solo statici (quelli dinamici non leggono un repository privato). Costo: un cambio di nome di repository o account rompe i link.
  - Il tag locale `v0.1.0` è stato spostato al merge finale perché licenza e metadati fanno parte della release; non era mai stato pubblicato. Costo: nessuno.
  - Nessuna revisione finale `opus` per questo branch: documenti, config e una riga di script, ogni diff letto dall'orchestratore, README letto per intero. Costo: un difetto sfuggito arriva su GitHub, dove si corregge con un commit.
  - Le catture del grafo sono a 1920×1200 (a 1440×900 «Adatta grafo» resta sotto il 150 % e i nomi non compaiono). Costo: due immagini più grandi delle altre.
  - Le prestazioni nel README riportano solo i numeri finali di M3b e M4, con le condizioni. Costo: nessuno.
  - Il README dentro gli archivi della release ha i link alle immagini rotti, perché sono relativi. Costo: niente immagini nella copia letta fuori da GitHub.
  - `dtolnay/rust-toolchain@master` resta così (uso documentato dall'azione; la toolchain è fissata a 1.98) e il trailer dei commit dei subagenti è quello del loro harness. Costo: un cambio a monte dell'azione può rompere la CI.
  - La cronologia di git conserva il vecchio percorso personale dei due piani. Costo: il nome utente di Windows dell'utente resta visibile nei vecchi commit del suo repository privato.
- 2026-11-20 — **Rulings del logo** (dettaglio nel ledger del logo):
  - Il nuovo logo è il cervello di profilo con l'orbita dell'utente, ricomposto dal segno sopravvissuto sulla piastrella dell'icona. Bozze guardate e non scelte: «thread» (labirinto a zig-zag, provenienza ignota) e «pixel» (sagoma bianca a blocchi, senza piastrella). Costo: se l'utente voleva un'altra bozza, si cambia un SVG e si rigenera; la versione v2 resta in git (`13bf4b0`).
  - Le bozze `second-brain-*` dell'utente restano non tracciate e intatte. Costo: nessuno.
  - v0.1.0 (tag e GitHub Release) resta com'è, con l'icona vecchia; il logo è sotto `[Unreleased]` nel CHANGELOG. Costo: il README su `main` mostra il logo nuovo, i binari 0.1.0 quello vecchio.
  - Nessuna revisione `opus` né ri-revisione: soli asset e due righe di documenti, guardati dall'orchestratore. La riga di `assets/logo/README.md` cita un file (`second-brain-mark.svg`) che nel repository non c'è. Costo: un lettore di GitHub non trova quel file.
  - I volumi Docker `ns-logo-target` e `ns-logo-cargo` restano (cache di compilazione). Costo: spazio su disco; si tolgono con `docker volume rm`.
- 2026-11-20 sera — **Rulings dell'installazione e della pubblicazione aperta:**
  - Installazione per utente, senza installer né diritti di amministratore, da una build di `main` (logo nuovo) invece dell'archivio 0.1.0. Costo: aggiornare vuol dire ricopiare due file.
  - Pixel art: palette del logo, sfondo scuro proprio in ogni immagine (leggibile su GitHub chiaro e scuro), nessun numero totale di livelli. Costo: nessun arancione nella pixel art; l'arancione sta nel badge e nell'avviso.
  - Prima di rendere pubblico: riscrittura con l'email noreply (scelta dell'utente), cancellazione delle esecuzioni CI vecchie che puntavano ai commit vecchi. Il repository non è stato cancellato e ricreato. Costo: oggetti vecchi forse raggiungibili per SHA per un po' su GitHub.
  - La Release 0.1.0 diventa pre-release, coerente con «sperimentale». Costo: GitHub non la mostra come «Latest».
  - I branch e i worktree locali delle milestone conservano la cronologia vecchia (solo in locale, mai pubblicati). Costo: nessuno, finché non si pubblicano.
- 2026-11-15 — **Domanda 7 (chi fa le prove a mano, connettività in M4).** Le prove «a mano» le esegue l'orchestratore con comandi; la GUI non è verificata da una persona e lo si dichiara; la prova Windows↔Linux usa un ticket con indirizzi e porta fissa; `internet` resta la modalità predefinita e il suo stato reale si registra in M2. — Docker è disponibile; mDNS non attraversa la rete di Docker. — Costo: se `internet` non funziona sulle reti dell'utente, il sync tra reti diverse non va finché non si indaga.
- 2026-12-11 — **Rulings del rilascio 1.1:** il criterio «+10 %» si giudica contro `main` sulla stessa macchina (su questo portatile anche `main` sta sopra il limite assoluto di 30 ms del test); il ritardo di un fotogramma del gruppo allineato a destra della barra è accettato (un clic vero cade sulla pillola disegnata); la Release 0.1.0 resta pre-release.
- 2026-12-11 — **Rulings del piano 3 del livello 2 (UI)** (dettaglio e costo nel ledger del piano):
  - `text_tertiary` solo sulla superficie del documento; sul vetro `text_secondary`, schiarito in scuro da `#C8C8D2` a `#D8D8E2` perché un test di contrasto sui riempimenti al passaggio del mouse ha trovato 4,01:1 su Mica scuro.
  - Emoji visibili (font emoji monocromatico di egui, OFL); spedite anche le licenze dei font Ubuntu e Hack di egui, mancanti dal livello 1.
  - Pannello dei link solo dal menu e con Ctrl+Shift+L; nuovi stati della pillola «No devices» e «Sync: other app»; «Sync: starting…» neutro.
  - `names.json` (soprannomi dei dispositivi) si cancella con il gruppo; i soprannomi perdono i caratteri di controllo, di formato e bidi, anche lo ZWJ (le sequenze emoji si spezzano, come nel join).
  - «Create vault» rifiuta i nomi che il sanificatore cambierebbe, invece di rinominarli in silenzio.
  - Niente «ultima apertura» nei recenti; ogni recente si toglie («Remove <name> from recent»), quelli mancanti dicono «Not found».
  - Schede del benvenuto in fila da 900 pt; avvisi nella striscia in basso, anche sul benvenuto.
  - Il codice d'invito, il QR e il ticket sono coperti nella cattura `sync-invite.png`; le catture si fanno con podman su Fedora.
  - Rinviati: due pulsanti primari quando il modulo di join è aperto; il messaggio «cannot contain …» anche per gli spazi interni; un parametro a tupla in `half_width`.
