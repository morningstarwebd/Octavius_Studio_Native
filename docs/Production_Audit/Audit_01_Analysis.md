Understood. We are using **Codex as an analytical investigator, not as an autonomous coding agent**.

The objective is to use its stronger code-reasoning capabilities to understand the actual implementation, collect precise evidence, identify the root causes, and then bring that information here so we can decide exactly what to fix.

### **Our operating protocol**

Allowed

**Investigation**

- Read and trace source code.
- Follow UI operations through TypeScript, Tauri, Rust, GPU and export layers.
- Inspect dependencies, interfaces, mathematical calculations and state ownership.
- Run read-only searches and inspect existing tests.
- Identify defects with exact file paths, line references and execution paths.
- Explain the root cause and provide reproducible evidence.

  Prohibited

  **Autonomous changes**
- No editing, creating, deleting or formatting files.
- No implementing fixes or refactoring.
- No installing or updating dependencies.
- No changing configuration, environment variables or project settings.
- No running migrations or modifying generated artifacts.
- No committing, staging or otherwise altering the worktree.
- No autonomous remediation, even when a defect appears obvious.

### **How we will work**

1. **Codex investigates:** It traces one subsystem or defect at a time and returns source-level evidence.
2. **We examine its findings:** We distinguish confirmed defects, suspected causes and missing runtime evidence.
3. **We identify the exact failure:** We establish the responsible function, state transition, calculation or interface contract.
4. **We decide the correction:** We determine the intended behaviour and the smallest appropriate change.
5. **Only after explicit authorization:** A separate implementation task can be considered.

### **What I will maintain**

I will treat the reports you share as an evolving evidence record, not as unquestionable conclusions. I'll maintain:

- Confirmed findings and their evidence.
- Exact source locations and call chains.
- Dependencies between defects.
- Unresolved questions.
- Runtime reproduction requirements.
- Proposed fixes, clearly separated from verified facts.

**One important rule:** A passing test does not automatically prove the workflow works, and a source-level defect does not automatically establish its runtime impact.

Our goal is not to produce a large audit document. It is to reach the exact technical cause of each problem so that we can fix Octavius Studio without introducing unnecessary changes.&#x20;