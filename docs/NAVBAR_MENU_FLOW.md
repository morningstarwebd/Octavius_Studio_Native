# Octavius Studio — NAV Bar Dropdown Flow (Mermaid)

Exact visible structure of the editor nav bar after dead-option removal:
top strip (`navbar.tsx`) + 9 dropdown menus (`menu-bar.tsx` base merged with
adopted rows from `menu-adoption/catalog.ts`). Chains run top → bottom in the
same order as each dropdown. Branches are submenus.

Legend:
- `-- "separator" -->` = the thin divider line between menu groups
- `[needs …]` = greyed out until that condition is met
- `(toggle)` = checkable show/hide or on/off item
- `(saved workspace names - dynamic)` = one row per user-saved workspace, created at runtime

```mermaid
flowchart TD

    %% ─── Top strip (outside the dropdowns) ───
    NAV["NAV BAR - top strip"]
    NAV --> BRAND["Logo + Octavius Studio + project name - display only"]
    NAV --> UNDO["Undo / Redo icons - visible on 2xl screens only"]
    NAV --> HEADS["9 menu headers - open on hover or click"]
    NAV --> PILLS["Workspace pills"]
    PILLS --> TP_EDIT["Edit"]
    PILLS --> TP_AGENT["Agenting"]
    PILLS --> TP_COLOR["Color"]
    PILLS --> TP_AUDIO["Audio"]
    NAV --> XVCS{"VCS cluster - desktop shell only"}
    XVCS --> XSV["Save Version"]
    XVCS --> XH["History"]
    NAV --> XAG["Agent X - toggle AI chat panel"]
    NAV --> XEXP["Export button - opens popover"]
    XEXP --> XGO["Export - MP4 native export (more formats in Export Workspace)"]

    HEADS --> FH
    HEADS --> EH
    HEADS --> CH
    HEADS --> SQH
    HEADS --> MH
    HEADS --> GH
    HEADS --> VH
    HEADS --> WH
    HEADS --> HH

    %% ─── File ───
    subgraph FG["File"]
        direction TB
        FH["File"] --> F_NEW["New"]
        F_NEW --> F_NEWP["Project..."]
        F_NEWP -- "separator" --> F_OPEN["Open Project..."]
        F_OPEN -- "separator" --> F_SAVE["Save"]
        F_SAVE --> F_SAVEAS["Save As..."]
        F_SAVEAS --> F_SAVECOPY["Save a Copy..."]
        F_SAVECOPY -- "separator" --> F_IMPORT["Import..."]
        F_IMPORT --> F_EXPORT["Export"]
        F_EXPORT --> F_EXPM["Media..."]
        F_EXPM --> F_EXPWS["Export Workspace..."]
        F_EXPWS --> F_EXPP["Octavius → Premiere Pro..."]
        F_EXPP --> F_EXPR["Octavius → DaVinci Resolve..."]
        F_EXPR --> F_INTER["Export Interchange - sibling item, not inside Export"]
        F_INTER --> F_EDL["EDL..."]
        F_EDL --> F_FCP["Final Cut Pro XML..."]
        F_FCP -- "separator" --> F_PROP["Get Media File Properties for Selection... [needs clip]"]
        F_PROP --> F_PSET["Project Settings..."]
    end

    %% ─── Edit ───
    subgraph EG["Edit"]
        direction TB
        EH["Edit"] --> E_UNDO["Undo"]
        E_UNDO --> E_REDO["Redo"]
        E_REDO -- "separator" --> E_CUT["Cut [needs active clip]"]
        E_CUT --> E_COPY["Copy [needs active clip]"]
        E_COPY --> E_PASTE["Paste [needs clipboard]"]
        E_PASTE --> E_PIN["Paste Insert [needs clipboard]"]
        E_PIN --> E_PAT["Paste Attributes... [needs clip + clipboard]"]
        E_PAT --> E_RAT["Remove Attributes... [needs clip]"]
        E_RAT --> E_CLEAR["Clear [needs selection]"]
        E_CLEAR --> E_RIP["Ripple Delete [needs selection]"]
        E_RIP --> E_SAM["Select All Matching [needs clip]"]
        E_SAM --> E_DUP["Duplicate [needs active clip]"]
        E_DUP --> E_SALL["Select All"]
        E_SALL --> E_DES["Deselect All [needs selection]"]
        E_DES -- "separator" --> E_MIN["Mark In"]
        E_MIN --> E_MOUT["Mark Out"]
        E_MOUT --> E_CM["Clear In and Out"]
        E_CM -- "separator" --> E_FIND["Find"]
        E_FIND --> E_PREF["Preferences..."]
    end

    %% ─── Clip ───
    subgraph CG["Clip"]
        direction TB
        CH["Clip"] --> C_UNLINK["Unlink [needs linked clip]"]
        C_UNLINK --> C_REN["Rename... [needs clip]"]
        C_REN --> C_SUB["Make Subclip... [needs clip + marked range]"]
        C_SUB --> C_LINK["Link [needs 2+ clips selected]"]
        C_LINK -- "separator" --> C_SPEED["Speed/Duration... [needs clip]"]
        C_SPEED --> C_INTERP["Time Interpolation [needs clip]"]
        C_INTERP --> C_IFS["Frame Sampling"]
        C_IFS --> C_IFB["Frame Blending"]
        C_IFB --> C_IFO["Optical Flow"]
        C_IFO -- "separator" --> C_EN["Enable (toggle) [needs clip]"]
        C_EN --> C_GAIN["Audio Gain... [needs audio clip]"]
        C_GAIN --> C_EXTRACT["Extract Audio [needs video clip]"]
        C_EXTRACT --> C_LABEL["Label [needs clip]"]
        C_LABEL --> C_L1["Aqua"]
        C_L1 --> C_L2["Blue"]
        C_L2 --> C_L3["Cyan"]
        C_L3 --> C_L4["Green"]
        C_L4 --> C_L5["Magenta"]
        C_L5 --> C_L6["Olive"]
        C_L6 --> C_L7["Orange"]
        C_L7 --> C_L8["Purple"]
        C_L8 --> C_L9["Red"]
        C_L9 --> C_L10["Rose"]
        C_L10 --> C_L11["Sky Blue"]
        C_L11 --> C_L12["Tan"]
        C_L12 --> C_L13["Yellow"]
        C_L13 --> C_L14["None"]
        C_L14 --> C_ROTO["Rotoscope Subject... [needs clip]"]
        C_ROTO --> C_SCALE["Scale to Frame Size [needs clip]"]
        C_SCALE --> C_FIT["Fit to Frame [needs clip]"]
        C_FIT --> C_FILL["Fill Frame [needs clip]"]
    end

    %% ─── Sequence ───
    subgraph SQG["Sequence"]
        direction TB
        SQH["Sequence"] --> SQ_SET["Sequence Settings..."]
        SQ_SET --> SQ_AE["Add Edit [needs clip at playhead]"]
        SQ_AE --> SQ_AEA["Add Edit to All Tracks [needs clip at playhead]"]
        SQ_AEA --> SQ_EXT["Extract [needs range or selection]"]
        SQ_EXT --> SQ_CLOSE["Close Gap [needs a gap]"]
        SQ_CLOSE --> SQ_GAP["Go to Gap"]
        SQ_GAP --> SQ_GN["Next in Sequence"]
        SQ_GN --> SQ_GP["Previous in Sequence"]
        SQ_GP --> SQ_ADD["Add Tracks..."]
        SQ_ADD --> SQ_DEL["Delete Tracks... [needs tracks]"]
        SQ_DEL -- "separator" --> SQ_RND["Render Previews In-to-Out"]
        SQ_RND --> SQ_CXL["Cancel Preview Render"]
        SQ_CXL --> SQ_SNAP["Snap in Timeline (toggle)"]
        SQ_SNAP --> SQ_TRANS["Apply Video Transition... [needs video/image clip]"]
    end

    %% ─── Markers ───
    subgraph MG["Markers"]
        direction TB
        MH["Markers"] --> M_ADD["Add Marker"]
        M_ADD --> M_MC["Mark Clip [needs clip]"]
        M_MC --> M_MS["Mark Selection [needs selection]"]
        M_MS --> M_CI["Clear In [needs Mark In]"]
        M_CI --> M_CO["Clear Out [needs Mark Out]"]
        M_CO --> M_GI["Go to In [needs Mark In]"]
        M_GI --> M_GO["Go to Out [needs Mark Out]"]
        M_GO --> M_CS["Clear Selected Marker [needs selected marker]"]
        M_CS --> M_CA["Clear All Markers [needs markers]"]
        M_CA --> M_RANGE["Add Range Marker [needs marked range]"]
        M_RANGE --> M_CH["Add Chapter Marker... [needs mark or marker]"]
        M_CH -- "separator" --> M_NX["Go To Next Marker [needs markers]"]
        M_NX --> M_PV["Go To Previous Marker [needs markers]"]
        M_PV -- "separator" --> M_ED["Edit Marker [needs selected marker]"]
    end

    %% ─── Graphics & Titles ───
    subgraph GG["Graphics & Titles"]
        direction TB
        GH["Graphics & Titles"] --> G_NEW["New Layer"]
        G_NEW --> G_TEXT["Text"]
        G_TEXT -- "separator" --> G_CAP["Add Caption at Playhead"]
    end

    %% ─── View ───
    subgraph VG["View"]
        direction TB
        VH["View"] --> V_ZI["Zoom In"]
        V_ZI --> V_ZO["Zoom Out"]
        V_ZO --> V_FIT["Fit in View"]
        V_FIT --> V_100["100%"]
        V_100 -- "separator" --> V_RUL["Show/Hide Rulers (toggle)"]
        V_RUL --> V_GUI["Show/Hide Guides (toggle)"]
        V_GUI --> V_SNAP["Snap to Clip Edges (toggle)"]
        V_SNAP --> V_RES["Playback Resolution"]
        V_RES --> V_FULL["Full"]
        V_FULL --> V_HALF["1/2"]
        V_HALF --> V_QTR["1/4"]
        V_QTR -- "separator" --> V_FS["Full Screen"]
    end

    %% ─── Window ───
    subgraph WG["Window"]
        direction TB
        WH["Window"] --> W_PP["Project Panel (toggle)"]
        W_PP --> W_PREV["Preview (toggle)"]
        W_PREV --> W_EC["Effect Controls (toggle)"]
        W_EC --> W_KF["Keyframe Panel (toggle)"]
        W_KF --> W_TL["Timeline (toggle)"]
        W_TL -- "separator" --> W_VS["Video Scopes (toggle)"]
        W_VS -- "separator" --> W_ROTO["Rotoscope Panel (toggle)"]
        W_ROTO -- "separator" --> W_BR["Browser (toggle)"]
        W_BR --> W_SAVE["Save Workspace..."]
        W_SAVE --> W_RESET["Reset to Saved Layout"]
        W_RESET --> W_LOAD["Load Workspace [needs saved workspace]"]
        W_LOAD --> W_L1["(saved workspace names - dynamic)"]
        W_L1 --> W_DEL["Delete Workspace [needs saved workspace]"]
        W_DEL --> W_D1["(saved workspace names - dynamic)"]
    end

    %% ─── Help ───
    subgraph HG["Help"]
        direction TB
        HH["Help"] --> H_KB["Keyboard Shortcuts"]
        H_KB --> H_GUIDE["User Guide"]
        H_GUIDE --> H_REQ["System Requirements"]
        H_REQ --> H_ABOUT["About"]
    end
```

## Notes

- **116 leaf options** total across the 9 dropdowns (File 14, Edit 19, Clip 29, Sequence 13, Markers 14, Graphics & Titles 2, View 11, Window 10 + 2 dynamic parents, Help 4).
- Window's last 4 rows (Save Workspace… / Reset to Saved Layout / Load Workspace / Delete Workspace) are the adopted workspace-layout rows; they sit at the bottom of the Window menu.
- File's `Export Interchange` is a sibling row after `Export`, with its own `EDL...` / `Final Cut Pro XML...` children.
- Zero permanently disabled rows remain; greyed rows are only the `[needs …]` conditional ones above.
- Sources: `apps/editor-ui/src/features/editor/navbar.tsx` (top strip),
  `apps/editor-ui/src/features/editor/menu-bar.tsx` (base dropdowns),
  `apps/editor-ui/src/features/editor/menu-adoption/catalog.ts` (adopted rows merged in at runtime).
