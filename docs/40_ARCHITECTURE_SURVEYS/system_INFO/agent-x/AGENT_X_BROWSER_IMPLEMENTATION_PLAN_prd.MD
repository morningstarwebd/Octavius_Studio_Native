# Octavius Studio — Agent X Interactive Browser & Web Research

## Product Requirements Document (PRD)

### Product status

**Concept / implementation specification**

### Purpose

This document defines the product experience we are adding to **Octavius Studio**: an AI-powered, interactive web browser controlled by Agent X.

The goal is not to create a generic browser inside the editor.

The goal is to make **Agent X capable of using the real web on the user's behalf**, while allowing the user to watch what it is doing, interact with the browser when necessary, and bring useful results directly into the editing workflow.

The experience should feel similar to the browser/research experience users associate with **Perplexity-style agentic browsing**, but visually and behaviorally integrated into Octavius Studio.

---

# 1. The core idea

Today, Agent X can understand the editing project and perform editing-oriented tasks such as:

* removing silence
* creating captions
* organizing media
* manipulating the timeline
* helping with editing operations

The next capability is:

> **Agent X can go to the web, search the web, open websites, navigate pages, interact with buttons and forms, find useful media or information, and bring the result back into Octavius.**

For example, a user could say:

> "I need a cinematic mountain sunset clip for this section."

Agent X should be able to:

1. Understand what the user needs.
2. Open its browser.
3. Search the web.
4. Navigate through search results.
5. Open relevant websites.
6. Inspect the actual pages.
7. Interact with the websites.
8. Find appropriate material.
9. Show the user what it found.
10. Download or otherwise obtain the permitted asset.
11. Bring it into Octavius.
12. Add it to the appropriate timeline location if requested.

The important difference is that **the user can actually see the browser working**.

---

# 2. This is NOT a screenshot/preview system

This is one of the most important requirements.

The browser must **not** be represented as:

* periodic screenshots
* a sequence of PNGs
* a fake browser preview
* a video stream
* an image generated from the browser
* a static representation of a webpage

The user should see an **actual interactive browser interface**.

The experience should visually communicate:

> "Agent X is currently browsing the internet."

Not:

> "Here is a screenshot of what Agent X saw."

The browser should therefore behave like a real browser from the user's perspective.

The user should be able to see:

* browser tabs
* address bar
* navigation controls
* webpage content
* scrolling
* forms
* buttons
* search fields
* links
* media
* loading states
* navigation between pages

And the agent should be able to interact with those elements.

---

# 3. Browser Use Pi

**Browser Use Pi is the primary browser-control layer.**

Its purpose in Octavius is to give Agent X the ability to operate an actual browser.

Agent X should be able to instruct the browser to:

* open a website
* search for something
* type text
* click buttons
* follow links
* navigate between pages
* scroll
* interact with forms
* inspect page content
* download permitted files
* navigate through multiple websites
* return information to the agent

The browser is therefore an **action environment for the AI agent**, not merely a source of search results.

### Example

User:

> "Find three royalty-free cinematic mountain clips."

Agent X:

```text
Understanding request
        ↓
Opening browser
        ↓
Searching web
        ↓
Opening relevant source
        ↓
Inspecting available clips
        ↓
Comparing results
        ↓
Selecting relevant material
        ↓
Downloading permitted asset
        ↓
Importing into Octavius
```

The user can watch this process happen.

---

# 4. Makra

**Makra is not the browser.**

Makra should be treated as a complementary research/extraction capability.

Its role is to help Agent X deal with information gathered from websites when the agent needs deeper extraction, processing, or structured understanding.

Conceptually:

### Browser Use Pi

> "Go to the website and operate it."

### Makra

> "Take the information/material we obtained and help process or extract what we need from it."

This separation is intentional.

We don't want Agent X to treat every web task as a simple search query.

Some tasks require:

* opening multiple pages
* collecting information
* extracting structured information
* comparing pages
* processing gathered information
* turning messy web information into something useful

Makra can assist with those research-oriented operations.

---

# 5. Browser + Agent X relationship

The browser should be treated as a **new capability of Agent X**, not as a separate product.

The user continues talking to:

> **Agent X**

They do not need to learn another interface or another AI assistant.

Agent X decides when browser access is useful.

For example:

### User

> "Find me a 4K aerial shot of Mumbai at sunset."

Agent X might respond:

> "I'll search for suitable footage."

Then the browser opens.

The user sees Agent X:

```text
Opening browser...
Searching for "Mumbai aerial sunset 4K footage"
Opening relevant sources...
Comparing available clips...
```

Meanwhile, the browser visibly navigates through the web.

---

# 6. The visual design

This is extremely important.

The existing Octavius interface has a **dark, professional video-editor aesthetic**.

The browser must belong to that environment without looking like another random application.

At the same time:

> **The browser itself should use a light/web-like interface.**

This contrast is intentional.

### Editor

Dark:

* charcoal
* black
* dark gray
* subtle borders
* purple accent
* restrained glass effects

### Browser

Light:

* white
* very light gray
* subtle borders
* normal webpage appearance
* standard web-browser controls
* soft shadow
* restrained glass/translucent outer shell

The browser should feel like a **real web surface placed inside Octavius**, rather than a dark panel pretending to be a browser.

---

# 7. Browser placement

The browser should **not become a new application tab inside the editor.**

It should **not replace the Agent X panel.**

It should **not be embedded inside the chat messages.**

It should be a **floating browser window/surface above the editor workspace**.

The relationship should look approximately like:

```text
┌───────────────────────────────────────────────────────────────┐
│                     OCTAVIUS STUDIO                           │
├─────────┬───────────────────────────────┬─────────────────────┤
│         │                               │                     │
│ Media   │        Editor / Preview       │      Agent X        │
│         │                               │       Chat          │
│         │                               │                     │
│         │     ┌─────────────────────┐   │                     │
│         │     │                     │   │                     │
│         │     │   BROWSER           │   │                     │
│         │     │                     │   │                     │
│         │     │   actual website    │   │                     │
│         │     │                     │   │                     │
│         │     └─────────────────────┘   │                     │
│         │                               │                     │
├─────────┴───────────────────────────────┴─────────────────────┤
│                         Timeline                              │
└───────────────────────────────────────────────────────────────┘
```

The editor remains visible around the browser.

The Agent X conversation remains visible beside it.

This is important because the user should simultaneously understand:

**what the agent is doing + where it is doing it + what is happening to their project.**

---

# 8. Floating window behavior

The browser should feel like a **premium floating workspace**, not a modal dialog.

It should have:

* rounded corners
* subtle border
* restrained shadow
* slight translucency around its outer frame
* clean title/header area
* browser controls
* draggable positioning
* resizable dimensions
* minimize/close controls
* sensible default placement

The visual treatment can borrow the general idea of floating surfaces used by modern premium desktop software.

However, it must remain **restrained**.

We specifically do not want:

* excessive glow
* huge gradients
* excessive glass blur
* neon effects
* oversized rounded cards
* futuristic sci-fi styling
* visually disconnected UI

The browser should look like:

> **a real browser professionally integrated into Octavius.**

---

# 9. Browser window structure

The floating browser should have a conventional browser structure.

### Top area

```text
┌─────────────────────────────────────────────┐
│ Agent X Browser                         — □ ×│
├─────────────────────────────────────────────┤
│ ‹  ›  ↻   ┌─────────────────────────────┐ + │
│           │ website address              │   │
│           └─────────────────────────────┘   │
├─────────────────────────────────────────────┤
│                                             │
│                 WEBSITE                     │
│                                             │
│                                             │
└─────────────────────────────────────────────┘
```

The browser should support multiple tabs where useful.

For example:

```text
YouTube
Pexels
Artlist
Google
Reference website
```

The agent can open additional tabs while researching.

---

# 10. The user should see the agent working

The browser and Agent X panel must be synchronized conceptually.

For example:

### Agent X

> Searching for cinematic mountain footage...

Browser:

> Google/search website opens.

Then:

### Agent X

> I found several potentially useful sources.

Browser:

> Search results are visible.

Then:

### Agent X

> Checking the first result...

Browser:

> First result opens.

Then:

### Agent X

> This clip appears to match the requested style.

Browser:

> The actual page is visible.

This creates the feeling that the user is **watching an AI use a computer**.

That is a major part of the product experience.

---

# 11. Example: finding a video

Suppose the timeline contains:

```text
V1 ───────────── existing footage ────────────

V2 ───────────── empty ───────────────────────
```

The user says:

> "Find a cinematic mountain sunset shot and put it on V2 at the playhead."

Agent X should understand both:

### Web task

Find appropriate footage.

### Editing task

Put it on V2 at the current playhead.

The workflow becomes:

```text
User request
      ↓
Agent X understands editing context
      ↓
Browser opens
      ↓
Search web
      ↓
Inspect results
      ↓
Choose suitable asset
      ↓
Obtain permitted asset
      ↓
Import into media
      ↓
Add to V2
      ↓
Place at playhead
      ↓
Confirm completion
```

The user can see the browser throughout the research stage.

---

# 12. Media discovery

The browser should make Agent X useful for discovering:

* stock footage
* reference videos
* images
* music
* sound effects
* fonts
* creative references
* tutorials
* articles
* technical documentation
* inspiration
* public datasets
* other legitimate downloadable assets

The exact websites available will depend on the website and its rules.

The product should not assume that every website permits automated downloading.

---

# 13. Search is not limited to one search engine

Agent X should be capable of navigating the web rather than depending entirely on a traditional search API.

This means the user can ask:

> "Search the web for..."

and Agent X can use the browser to perform the research.

This is particularly important to the product vision because the agent is intended to behave like a **computer-using assistant**, rather than merely an LLM connected to a search endpoint.

---

# 14. Agent X can research before acting

The agent should not immediately modify the project simply because it found something.

For research tasks, the user should be able to see:

```text
Searching...
Reviewing...
Comparing...
Found several options...
```

Then Agent X can either:

### Automatically proceed

When the user's instruction clearly authorizes the action.

or

### Ask for confirmation

When the action has meaningful consequences.

For example:

> "I found three suitable clips. Do you want me to add the first one to V2?"

This distinction should be part of the product experience.

---

# 15. Authentication

Some websites require authentication.

The system should **not attempt to secretly obtain or bypass credentials**.

Instead, the browser should allow the user to authenticate normally.

Example:

```text
Agent opens website
       ↓
Website asks user to sign in
       ↓
Agent X pauses
       ↓
User sees authentication page
       ↓
User signs in
       ↓
Agent continues
```

The browser should remain visible during this process.

The user should be able to type passwords or complete authentication themselves.

---

# 16. Authentication should be reusable

Where appropriate, authenticated browser sessions should persist so users don't have to sign in every time.

For example:

```text
User signs into Pexels
       ↓
Browser session saved
       ↓
Next research task
       ↓
Pexels already authenticated
```

The user should have control over those sessions.

They should be able to:

* sign out
* clear session data
* remove a website session
* understand which websites are authenticated

---

# 17. Permission model

Agent X should distinguish between different levels of authority.

### Low-impact actions

Examples:

* search
* open webpage
* read information
* scroll
* compare results

These can generally happen automatically after the user asks Agent X to research something.

### Medium-impact actions

Examples:

* downloading a file
* importing an asset
* adding media to the timeline

These may proceed when explicitly requested by the user.

### High-impact actions

Examples:

* publishing content
* sending a message
* purchasing something
* deleting important data
* submitting a form with consequential information
* making a payment

These should require explicit user confirmation.

The principle is:

> **The more consequential the action, the more explicit the user's authorization should be.**

---

# 18. User should always remain in control

Agent X should never make the user feel that the browser has taken over their computer.

The user should be able to:

* pause Agent X
* stop the current task
* close the browser
* manually interact with the browser
* take control from the agent
* resume agent control
* start a new task

There should be a clear way to stop an ongoing browser operation.

---

# 19. Agent control vs user control

A useful conceptual state model is:

```text
AGENT CONTROL
      ↓
Browser is being operated automatically
      ↓
USER TAKES CONTROL
      ↓
User interacts manually
      ↓
USER RETURNS CONTROL
      ↓
Agent continues
```

This is important for authentication, CAPTCHA-like situations, websites requiring human interaction, or simply when the user wants to inspect something themselves.

---

# 20. CAPTCHA and anti-bot situations

Agent X should not attempt to bypass security mechanisms.

If a website requires a human verification step:

```text
Agent pauses
      ↓
Browser remains visible
      ↓
User completes verification
      ↓
Agent resumes where appropriate
```

The user should not be forced to restart the entire research task.

---

# 21. Downloads

When Agent X finds a downloadable asset, the user should have visibility into what is happening.

For example:

```text
Agent X
Downloading selected footage...

[ mountain_sunset_4k.mp4 ]
```

After download:

```text
Downloaded
↓
Importing into Media
↓
Ready
```

The asset should then appear naturally inside the existing Media area of Octavius.

---

# 22. Timeline integration

This is where the feature becomes substantially more powerful than a generic AI browser.

The browser is not the destination.

**The editor is the destination.**

For example:

> "Find a close-up shot of a camera and put it after this clip."

Agent X should be able to:

1. Search the web.
2. Find footage.
3. Obtain the permitted asset.
4. Import it.
5. Place it on the timeline.
6. Position it correctly.
7. Potentially perform additional editing operations.

The user can watch the result appear in the actual editor.

---

# 23. Browser-to-editor actions

Potential future actions include:

### Media

* Download asset
* Import asset
* Rename asset
* Organize asset

### Timeline

* Add to timeline
* Add to V1/V2/V3
* Add to A1/A2/A3
* Insert at playhead
* Replace selected clip
* Place after selected clip

### Editing

* Trim
* Split
* Create captions
* Apply transition
* Apply effects
* Adjust timing
* Create B-roll sequence

The browser is therefore connected to the broader Agent X editing capability.

---

# 24. Research mode

Agent X should also work without modifying the project.

Example:

> "Research the best settings for shooting S-Log3 on the FX3."

Agent X can:

```text
Search web
    ↓
Open manufacturer documentation
    ↓
Open relevant articles
    ↓
Compare information
    ↓
Summarize findings
```

The browser remains visible while this happens.

The result is then presented in the Agent X conversation.

---

# 25. Multi-source research

Agent X should be able to work across multiple websites.

For example:

```text
Google
 ↓
Sony documentation
 ↓
YouTube
 ↓
camera forum
 ↓
technical article
 ↓
comparison
```

The user should be able to see the browser moving between these sources.

This makes the system feel much more like an autonomous research assistant than a search box.

---

# 26. Browser tabs

Tabs should be useful for research.

Example:

```text
[Google Search]
[Pexels]
[YouTube]
[Reference]
```

Agent X can open new tabs when comparing sources.

The user can also manually switch tabs.

---

# 27. Browser history and navigation

The browser should behave naturally.

It should support:

* back
* forward
* refresh
* URL/address navigation
* tabs
* page scrolling
* normal webpage interaction

The interface should look sufficiently familiar that the user immediately understands it.

---

# 28. The browser should not visually overpower the editor

This was an important design lesson from the visual exploration.

The browser is prominent when active, but it should not make Octavius look like a web browser with a video editor attached.

The hierarchy is:

```text
Octavius Studio
    ↓
Video editing
    ↓
Agent X
    ↓
Interactive browser when needed
```

The browser is a **temporary working surface**.

When closed, the normal editor returns to full prominence.

---

# 29. Browser opening behavior

When Agent X decides browsing is necessary:

```text
Agent X panel
       ↓
"Opening browser..."
       ↓
Floating browser appears
       ↓
Browser positions itself automatically
       ↓
Agent begins navigation
```

The browser should open close to the Agent X panel so the relationship is obvious.

It should not appear randomly across the desktop.

---

# 30. Browser closing behavior

When the task is complete:

The browser can remain open if the user may want to inspect the result.

Agent X might say:

> "I found the clip and added it to V2."

The user can then close the browser manually.

For short research tasks, the browser may also collapse automatically after completion, provided this behavior doesn't hide something the user needs to inspect.

---

# 31. The browser should remember context during the task

If Agent X searches:

> "Find a cinematic mountain clip."

and then the user says:

> "No, something darker."

Agent X should understand that the second request modifies the existing browser research context.

The user should not need to repeat:

> "Search for a cinematic mountain clip..."

---

# 32. Browser state should belong to the Agent X session

The browser should conceptually belong to the current Agent X task/session.

This means Agent X knows:

* what it searched
* which pages it opened
* which result it selected
* what it downloaded
* what it imported
* what action it performed

This gives the conversation continuity.

---

# 33. Agent activity visibility

Agent X should provide concise activity updates rather than overwhelming the user.

Example:

```text
Agent X

✓ Opened browser
✓ Searched for mountain sunset footage
✓ Reviewed 8 results
✓ Found a 4K clip
↓ Downloading...
```

The browser provides the visual evidence.

The chat provides the semantic explanation.

This division is important:

> **Browser = what the agent is doing.**

> **Chat = why the agent is doing it.**

---

# 34. Error handling

If something fails, Agent X should explain it in normal language.

For example:

> "The website blocked automated access, so I couldn't retrieve the clip."

or:

> "This site requires you to sign in. I've paused here so you can authenticate."

or:

> "The download isn't available from this source."

The browser should remain open when the user can potentially resolve the problem.

---

# 35. Network availability

Because this is a web-browsing capability, internet access is naturally required for web tasks.

The rest of Octavius should continue functioning normally when the internet is unavailable.

For example:

```text
Internet unavailable

Video editing       → works
Timeline             → works
Native preview       → works
Native export        → works
Local media          → works

Web research         → unavailable
Browser search       → unavailable
```

The browser capability should communicate this clearly rather than making the entire editor appear broken.

---

# 36. Privacy

The browser should maintain a clear separation between:

### User's local editor data

and

### Information intentionally exposed to the web/AI.

Agent X should not automatically expose the user's entire project to websites.

For example, if the user asks:

> "Find footage of a rainy city."

there is no reason to send the user's project files anywhere.

Likewise, local media should remain local unless the user explicitly asks for an external service to process something.

---

# 37. Sensitive information

Agent X should avoid exposing:

* passwords
* private files
* private project information
* authentication tokens
* personal information

unless the user explicitly initiates an action that requires such information.

Authentication should happen through the visible browser experience rather than asking the AI to receive passwords in chat.

---

# 38. Licensing awareness

Because Octavius is a video editor, downloaded material can have significant licensing implications.

Agent X should be able to tell the user when available information indicates:

* commercial-use restrictions
* attribution requirements
* editorial-only usage
* licensing requirements
* source information

The system should preserve source information where practical.

For imported assets, useful metadata could include:

```text
Source
Website
Original URL
Author/creator
Download date
License information
```

This can become extremely valuable for professional creators.

---

# 39. Asset provenance

A future asset could carry information such as:

> **Mountain Sunset 4K**
>
> Source: Pexels
> Creator: …
> License: …
> Retrieved: …
> Original source: …

This means users don't simply receive a mysterious downloaded file.

They know where it came from.

---

# 40. Browser search should be multimodal eventually

Although the initial implementation can focus on text instructions, the longer-term product can support requests such as:

> "Find something visually similar to this."

or:

> "Find footage that matches this color palette."

or:

> "Find a B-roll shot similar to the selected clip."

The browser capability can then become part of a broader visual research system.

This is a future capability, not a requirement for the first release.

---

# 41. Why we are avoiding the screenshot trap

A core product requirement is that **the browser must not depend on visual screenshots as its only representation of state**.

The product should remain usable with agent models that don't have sophisticated vision capabilities.

The agent should have access to the browser's actual interaction/state information where possible, while the **human user gets the visual browser interface**.

This creates two separate concerns:

```text
Agent understanding
        +
Actual browser interaction
        +
Human-visible browser UI
```

They should not be conflated into:

```text
Screenshot → AI vision → click approximate location
```

The user experience should therefore remain robust even when the selected AI model isn't a vision model.

---

# 42. Agent X should be model-agnostic

The feature should not fundamentally depend on one particular AI provider.

The existing Agent X concept already allows AI providers to be configured.

The browser capability should follow the same philosophy.

The user can use their configured provider while Agent X provides the same browser capability.

The browser is therefore a **tool available to the agent**, not an AI model itself.

---

# 43. Example complete experience

### User

> "I need some cinematic rainy-city B-roll for this section. Find something suitable and add it above the current clip."

### Agent X

> I'll look for suitable footage.

### Browser appears

The user sees a light browser floating above the dark Octavius editor.

Agent X navigates:

```text
Search
 ↓
Stock footage website
 ↓
Results
 ↓
Several candidate clips
```

Agent X evaluates them.

### Agent X

> I found a suitable 4K rainy-city clip.

The browser opens the selected result.

The user sees the actual webpage.

Agent X downloads the permitted asset.

Then:

```text
Downloaded
      ↓
Imported into Media
      ↓
Added to V2
      ↓
Positioned at playhead
```

The timeline updates.

### Agent X

> Added the rainy-city B-roll to V2 at the playhead.

The user can close the browser and continue editing.

---

# 44. Example research experience

### User

> "Find out how Sony recommends exposing S-Log3 and summarize it for me."

Agent X:

```text
Opening browser
       ↓
Searching
       ↓
Sony documentation
       ↓
Additional technical sources
       ↓
Comparing information
```

The browser shows the actual websites.

The Agent X panel shows:

```text
✓ Sony documentation found
✓ Additional sources reviewed
✓ Information compared
```

Then Agent X provides the summary.

No timeline modification occurs.

---

# 45. Example mixed workflow

This is where the feature becomes particularly powerful.

### User

> "Find three references for a cinematic coffee commercial, download two suitable background music tracks, and create a rough sequence using them."

Agent X can coordinate:

```text
Research
 ↓
Browser
 ↓
References
 ↓
Music search
 ↓
Downloads
 ↓
Media import
 ↓
Timeline operations
 ↓
Rough edit
```

The browser is only one part of the overall Agent X workflow.

---

# 46. What the user should perceive

The entire feature should ultimately feel like:

> **"I have an AI editor that can use the internet when it needs something."**

Not:

> "I have a browser plugin."

That distinction is central to the product.

---

# 47. MVP scope

The first implementation should focus on the essential experience.

### Browser

* Real interactive browser
* Floating window
* Light web interface
* Tabs
* Address/navigation controls
* Real webpage rendering
* Agent-controlled typing/clicking/navigation
* User manual interaction
* Browser close/minimize/resize
* Basic downloads

### Agent X

* Open browser
* Search web
* Navigate websites
* Read/research
* Select useful results
* Explain actions
* Pause when user intervention is needed
* Stop/cancel browser task

### Octavius integration

* Download asset
* Import asset
* Add to Media
* Add to timeline
* Position at playhead
* Work with V1/V2/V3 and A1/A2/A3 where applicable

### Authentication

* Visible login
* User-controlled credentials
* Persistent sessions where appropriate
* Logout/session clearing

---

# 48. Phase 2

After the basic experience works:

* multi-source research
* better asset comparison
* source/license metadata
* automatic asset organization
* browser task history
* research summaries
* richer timeline actions
* user takeover/resume
* multiple browser tabs
* better download management
* improved browser-to-editor workflows

---

# 49. Phase 3 — Agentic creative workflow

Eventually Agent X should be capable of something closer to:

> "I'm making a 30-second cinematic travel reel about Kolkata. Find suitable B-roll, music references, title inspiration and color references, then build a rough sequence."

Agent X could:

```text
Research
   ↓
Web
   ↓
Collect references
   ↓
Find media
   ↓
Import
   ↓
Organize
   ↓
Edit
   ↓
Caption
   ↓
Apply effects
   ↓
Prepare sequence
```

The browser becomes one of the agent's senses/tools rather than a standalone feature.

---

# 50. What we explicitly do NOT want

### Do not build:

* a separate browser application
* a browser-only tab inside Octavius
* a browser embedded inside chat messages
* a screenshot viewer
* a PNG browser preview
* a video stream pretending to be a browser
* an overly futuristic/glowing UI
* a dark browser that clashes with normal websites
* an interface that covers the entire editor unnecessarily
* a system that forces the user to manually configure Python/Node/Chromium
* a system that requires the user to provide passwords to the AI

---

# 51. Final visual direction

The target visual relationship is:

**Octavius**

Dark, professional, cinematic, editing-focused.

**Agent X**

Dark, integrated assistant panel.

**Browser**

Light, clean, realistic web interface.

**Floating surface**

Subtle glass/frosted outer treatment, restrained shadow, rounded corners, premium desktop-app positioning.

Conceptually:

```text
                 OCTAVIUS STUDIO
┌──────────────────────────────────────────────────────────────┐
│ Dark editor workspace                                        │
│                                                              │
│   Editor / Preview          ┌─────────────────────────────┐   │
│                             │ Agent X Browser             │   │
│   Media                     │                             │   │
│                             │ Tabs                        │   │
│                             │ Address bar                 │   │
│                             ├─────────────────────────────┤   │
│                             │                             │   │
│                             │ Actual website              │   │
│                             │                             │   │
│                             │                             │   │
│                             └─────────────────────────────┘   │
│                                                  Agent X      │
│                                                  Chat         │
│                                                              │
│ ───────────────────── Timeline ───────────────────────────── │
└──────────────────────────────────────────────────────────────┘
```

The **browser floats over the editor**, close to Agent X, but the editor underneath remains recognizable and alive.

---

# 52. Product philosophy

The entire feature can be reduced to five principles:

### 1. **Agent, not search box**

Agent X should be able to actually use the web.

### 2. **Real browser, not screenshots**

The user sees a genuine interactive browser.

### 3. **Human-visible automation**

The user can watch the agent search, navigate, click and work.

### 4. **Web → Editor**

The purpose of browsing is ultimately to help the editing workflow.

### 5. **Human remains in control**

Authentication, sensitive actions, purchases, consequential submissions and other high-impact operations require appropriate user involvement.

---

# 53. The final experience

The finished Octavius experience should feel like this:

> **You're editing a video.**
>
> You ask Agent X for something.
>
> Agent X realizes it needs information or media from the internet.
>
> A beautiful, light browser surface appears over the editor.
>
> You watch the actual website open.
>
> Agent X searches.
>
> It types.
>
> It clicks.
>
> It navigates.
>
> It researches.
>
> It finds what you asked for.
>
> You can take control whenever you want.
>
> Agent X brings the useful result back into Octavius.
>
> The asset appears in your Media panel or timeline.
>
> The browser can disappear.
>
> **You continue editing.**

That is the product we are building: **not a browser bolted onto a video editor, but an AI editing agent that has a real browser as one of its working tools.**
