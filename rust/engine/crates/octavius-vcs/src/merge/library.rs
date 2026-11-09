//! Typed three-way merge for `Project.folders` and `Project.uploads`
//! (Phase 3, Item 15). Membership presence keyed on `id`; per-field presence
//! merge with typed conflicts at `folder.<field>` / `upload.<field>`;
//! delete-vs-modify → entity-level `ModifiedDeleted` (contested entity
//! omitted — publication blocked). Output order: `id` ascending (canonical).

use octavius_core::model::{ProjectFolder, UploadedFile};
use std::collections::HashMap;

use super::conflict::MergeConflict;
use super::entity::merge_scalar;
use super::presence::{self, MembershipMergeResult};

pub fn merge_folders(
    base: &[ProjectFolder],
    ours: &[ProjectFolder],
    theirs: &[ProjectFolder],
    conflicts: &mut Vec<MergeConflict>,
) -> Vec<ProjectFolder> {
    let map = |v: &[ProjectFolder]| -> HashMap<String, ProjectFolder> {
        v.iter().map(|f| (f.id.clone(), f.clone())).collect()
    };
    let b = map(base);
    let o = map(ours);
    let t = map(theirs);
    let MembershipMergeResult { entities, conflicts: mem_conflicts, .. } = presence::merge_membership(
        &b, &o, &t, "folder",
        |a: &ProjectFolder, b: &ProjectFolder| a == b,
        merge_folder_fields,
    );
    conflicts.extend(mem_conflicts);
    let mut vec: Vec<ProjectFolder> = entities.into_values().collect();
    vec.sort_by(|a, b| a.id.cmp(&b.id));
    vec
}

fn merge_folder_fields(
    id: &str,
    b_opt: Option<&ProjectFolder>,
    o: &ProjectFolder,
    t: &ProjectFolder,
) -> (ProjectFolder, Vec<MergeConflict>) {
    let mut sub_conflicts = Vec::new();
    let mut f = o.clone();
    macro_rules! field {
        ($path:expr, $name:ident) => {
            f.$name = merge_scalar($path, "folder", id, b_opt.map(|x| &x.$name), &o.$name, &t.$name, &mut sub_conflicts);
        };
    }
    field!("folder.name", name);
    field!("folder.created_at", created_at);
    (f, sub_conflicts)
}

pub fn merge_uploads(
    base: &[UploadedFile],
    ours: &[UploadedFile],
    theirs: &[UploadedFile],
    conflicts: &mut Vec<MergeConflict>,
) -> Vec<UploadedFile> {
    let map = |v: &[UploadedFile]| -> HashMap<String, UploadedFile> {
        v.iter().map(|f| (f.id.clone(), f.clone())).collect()
    };
    let b = map(base);
    let o = map(ours);
    let t = map(theirs);
    let MembershipMergeResult { entities, conflicts: mem_conflicts, .. } = presence::merge_membership(
        &b, &o, &t, "upload",
        |a: &UploadedFile, b: &UploadedFile| a == b,
        merge_upload_fields,
    );
    conflicts.extend(mem_conflicts);
    let mut vec: Vec<UploadedFile> = entities.into_values().collect();
    vec.sort_by(|a, b| a.id.cmp(&b.id));
    vec
}

fn merge_upload_fields(
    id: &str,
    b_opt: Option<&UploadedFile>,
    o: &UploadedFile,
    t: &UploadedFile,
) -> (UploadedFile, Vec<MergeConflict>) {
    let mut sub_conflicts = Vec::new();
    let mut f = o.clone();
    macro_rules! field {
        ($path:expr, $name:ident) => {
            f.$name = merge_scalar($path, "upload", id, b_opt.map(|x| &x.$name), &o.$name, &t.$name, &mut sub_conflicts);
        };
    }
    // `upload_type` carries serde rename="type" and `persist_status`/`asset_ref`
    // are Option<_> — all presence-merged like any other field.
    field!("upload.file_name", file_name);
    field!("upload.file_path", file_path);
    field!("upload.file_size", file_size);
    field!("upload.content_type", content_type);
    field!("upload.type", upload_type);
    field!("upload.object_url", object_url);
    field!("upload.status", status);
    field!("upload.progress", progress);
    // created_at merged once below (it is the same field for folders and uploads).
    field!("upload.duration", duration);
    field!("upload.width", width);
    field!("upload.height", height);
    field!("upload.fps", fps);
    field!("upload.color", color);
    field!("upload.folder_id", folder_id);
    field!("upload.probe", probe);
    field!("upload.persist_status", persist_status);
    field!("upload.asset_ref", asset_ref);
    field!("upload.decode_strategy", decode_strategy);
    field!("upload.native_path", native_path);
    field!("upload.source_url", source_url);
    f.created_at = merge_scalar("upload.created_at", "upload", id, b_opt.map(|x| &x.created_at), &o.created_at, &t.created_at, &mut sub_conflicts);
    (f, sub_conflicts)
}
