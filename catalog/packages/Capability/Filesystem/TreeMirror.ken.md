# Tree mirror

Plan the actions needed to mirror one relative directory listing into another.

## Contents

- [Motivation](#motivation)
- [Definition](#definition)
- [Using it](#using-it)
- [Laws & proofs](#laws--proofs)
- [Design notes](#design-notes)
- [References](#references)
- [Trust & derivation](#trust--derivation)

## Motivation

Separate directory reconciliation from filesystem effects. A caller observes
source and target entries, constructs the plan, and executes it in order. The
plan can be checked without filesystem permissions or an open directory.

## Definition

```ken
import Capability.Filesystem.Path.Posix (MkPath, path_valid, path_join_valid)

import Core.Classes.LawfulClasses
  (IsTrue,
    DecEq,
    DecEq_instance_List,
    DecEq_instance_UInt8,
    bool_and,
    bool_not,
    bool_or,
    bool_false_of_not_true)

import Core.Logic.Conjunction (and_fst, and_snd)

import Core.Logic.Transport (cong, sym, trans)

import Core.Logic.Or (Inl, Inr)

import Data.Collections.Derived
  (list_append,
    filter,
    map,
    sort,
    list_elem,
    list_elem_head,
    list_elem_later,
    list_elem_filter_sound,
    list_elem_filter_complete)

import Data.Collections.List (length)

import Data.Numeric.Nat.Order (leq_nat)

pub data EntryKind = EntryFile Int | EntryDirectory Int | EntryOther

pub data Entry = MkEntry (List (List UInt8)) EntryKind

pub data MirrorAction =
  PruneFile (List (List UInt8))
  | PruneDirectory (List (List UInt8))
  | MakeDirectory (List (List UInt8))
  | CopyFile (List (List UInt8)) Int
  | SetDirectoryMode (List (List UInt8)) Int
  | RefuseEntry (List (List UInt8))

pub data Node = NodeFile Bytes Int | NodeDirectory Int | NodeOther

export EntryFile,
  EntryDirectory,
  EntryOther,
  MkEntry,
  PruneFile,
  PruneDirectory,
  MakeDirectory,
  CopyFile,
  SetDirectoryMode,
  RefuseEntry,
  NodeFile,
  NodeDirectory,
  NodeOther

pub fn mirror_plan
      (excluded : List (List (List UInt8))) (source : List Entry) (target : List Entry)
    : List MirrorAction =
  list_append
    MirrorAction
    (prunes excluded source target)
    (list_append
      MirrorAction
      (makes excluded source target)
      (list_append
        MirrorAction
        (copies excluded source)
        (list_append
          MirrorAction
          (directory_modes excluded source)
          (refusals excluded source))))

pub const MirrorPathsConfined : Prop =
  (excluded : List (List (List UInt8)))
    → (source : List Entry)
    → (target : List Entry)
    → IsTrue
    (all_actions (action_confined source target) (mirror_plan excluded source target))

pub theorem mirror_paths_confined : MirrorPathsConfined =
  λexcluded.
    λsource.
      λtarget.
        let
          check = action_confined source target;
          prune_steps = prunes excluded source target;
          make_steps = makes excluded source target;
          copy_steps = copies excluded source;
          mode_steps = directory_modes excluded source;
          refuse_steps = refusals excluded source;
          finish_steps = list_append MirrorAction mode_steps refuse_steps;
          write_steps = list_append MirrorAction copy_steps finish_steps;
          build_steps = list_append MirrorAction make_steps write_steps
        in
          all_actions_append
            check
            prune_steps
            build_steps
            (prunes_confined excluded source target)
            (all_actions_append
              check
              make_steps
              write_steps
              (makes_confined excluded source target)
              (all_actions_append
                check
                copy_steps
                finish_steps
                (copies_confined excluded source target)
                (all_actions_append
                  check
                  mode_steps
                  refuse_steps
                  (directory_modes_confined excluded source target)
                  (all_mapped
                    check
                    (λentry. RefuseEntry (entry_path entry))
                    (refusal_entries excluded source)
                    (λentry. λmember. Proved)))))

pub theorem confined_join
      (root : List (List UInt8)) (path : List (List UInt8))
    : IsTrue (path_confined root)
      → IsTrue (path_confined path)
      → IsTrue (path_confined (list_append (List UInt8) root path)) =
  match root {
    Nil ↦ λroot_confined. λpath_confined_proof. absurd root_confined;
    Cons segment rest ↦
      λroot_confined.
        λpath_confined_proof.
          let
            base = Cons (List UInt8) segment rest;
            joined = list_append (List UInt8) base path;
            base_valid = confined_valid base root_confined;
            child_valid = confined_valid path path_confined_proof
          in
            (proof intro for bool_and)
              (path_valid (MkPath False joined))
              (ordinary_segments joined)
              (path_join_valid (MkPath False base) (MkPath False path) base_valid child_valid)
              (ordinary_append
                base
                path
                (confined_ordinary base root_confined)
                (confined_ordinary path path_confined_proof))
  }

pub const MirrorReproducesSource : Prop =
  (excluded : List (List (List UInt8)))
    → (source : List Entry)
    → (target : List Entry)
    → (source_contents : List (List UInt8) → Bytes)
    → (target_contents : List (List UInt8) → Bytes)
    → IsTrue
    (distinct_paths source)
    → IsTrue
    (distinct_paths target)
    → IsTrue
    (target_clean target)
    → (query : List (List UInt8))
    → Equal
    (Option Node)
    (run_plan
      source_contents
      (mirror_plan excluded source target)
      (view_of target_contents (filter Entry (target_listed target) target))
      query)
    (mirrored_view source_contents target_contents excluded source target query)

pub theorem mirror_reproduces_source : MirrorReproducesSource =
  λexcluded.
    λsource.
      λtarget.
        λsource_contents.
          λtarget_contents.
            λsource_distinct.
              λtarget_distinct.
                λclean.
                  λquery.
                    reproduce_query
                      excluded
                      source
                      target
                      source_contents
                      target_contents
                      source_distinct
                      target_distinct
                      clean
                      query

pub fn mirrored_view
      (source_contents : List (List UInt8) → Bytes)
      (target_contents : List (List UInt8) → Bytes)
      (excluded : List (List (List UInt8)))
      (source : List Entry)
      (target : List Entry)
    : List (List UInt8) → Option Node =
  λquery.
    match held_path excluded source query {
      True ↦ view_of target_contents (filter Entry (target_listed target) target) query;
      False ↦ accepted_view source_contents excluded source query
    }

pub fn action_outside (held : List (List UInt8) → Bool) (action : MirrorAction) : Bool =
  match action {
    RefuseEntry _ ↦ True;
    PruneFile path ↦ bool_not (held path);
    PruneDirectory path ↦ bool_not (held path);
    MakeDirectory path ↦ bool_not (held path);
    CopyFile path _ ↦ bool_not (held path);
    SetDirectoryMode path _ ↦ bool_not (held path)
  }

pub const MirrorRefusalsHandsOff : Prop =
  (excluded : List (List (List UInt8)))
    → (source : List Entry)
    → (target : List Entry)
    → IsTrue
    (all_actions
      (action_outside (held_path excluded source))
      (mirror_plan excluded source target))

pub theorem mirror_refusals_hands_off : MirrorRefusalsHandsOff =
  λexcluded.
    λsource.
      λtarget.
        let
          check = action_outside (held_path excluded source);
          prune_steps = prunes excluded source target;
          make_steps = makes excluded source target;
          copy_steps = copies excluded source;
          mode_steps = directory_modes excluded source;
          refuse_steps = refusals excluded source;
          finish_steps = list_append MirrorAction mode_steps refuse_steps;
          write_steps = list_append MirrorAction copy_steps finish_steps;
          build_steps = list_append MirrorAction make_steps write_steps
        in
          all_actions_append
            check
            prune_steps
            build_steps
            (prunes_outside excluded source target)
            (all_actions_append
              check
              make_steps
              write_steps
              (makes_outside excluded source target)
              (all_actions_append
                check
                copy_steps
                finish_steps
                (copies_outside excluded source)
                (all_actions_append
                  check
                  mode_steps
                  refuse_steps
                  (directory_modes_outside excluded source)
                  (all_mapped
                    check
                    refuse_action
                    (refusal_entries excluded source)
                    (λentry. λmember. Proved)))))

fn path_eq (left : List (List UInt8)) (right : List (List UInt8)) : Bool =
  (DecEq_instance_List (List UInt8) (DecEq_instance_List UInt8 DecEq_instance_UInt8)).eq
    left
    right

fn segment_eq (left : List UInt8) (right : List UInt8) : Bool =
  (DecEq_instance_List UInt8 DecEq_instance_UInt8).eq left right

fn ordinary_segment (segment : List UInt8) : Bool =
  bool_not
    (bool_or
      (segment_eq segment (bytes_to_list (bytes_encode ".")))
      (segment_eq segment (bytes_to_list (bytes_encode ".."))))

fn ordinary_segments (path : List (List UInt8)) : Bool =
  match path {
    Nil ↦ True;
    Cons segment rest ↦ bool_and (ordinary_segment segment) (ordinary_segments rest)
  }

pub fn path_confined (path : List (List UInt8)) : Bool =
  match path {
    Nil ↦ False;
    Cons segment rest ↦
      bool_and
        (path_valid (MkPath False (Cons (List UInt8) segment rest)))
        (ordinary_segments (Cons (List UInt8) segment rest))
  }

pub fn path_prefix (prefix : List (List UInt8)) (path : List (List UInt8)) : Bool =
  match prefix {
    Nil ↦ True;
    Cons first rest ↦
      match path {
        Nil ↦ False;
        Cons segment tail ↦ bool_and (segment_eq first segment) (path_prefix rest tail)
      }
  }

fn excluded_path (excluded : List (List (List UInt8))) (path : List (List UInt8)) : Bool =
  match excluded {
    Nil ↦ False;
    Cons prefix rest ↦ bool_or (path_prefix prefix path) (excluded_path rest path)
  }

fn entry_path (entry : Entry) : List (List UInt8) =
  match entry {
    MkEntry path _ ↦ path
  }

fn any_entry (p : Entry → Bool) (listing : List Entry) : Bool =
  match listing {
    Nil ↦ False;
    Cons entry rest ↦ bool_or (p entry) (any_entry p rest)
  }

data DirectoryIndex = MkDirectoryIndex Bool (List (Pair (List UInt8) DirectoryIndex))

const empty_directories : DirectoryIndex =
  MkDirectoryIndex False (Nil (Pair (List UInt8) DirectoryIndex))

fn update_directory_edge
      (segment : List UInt8)
      (update : DirectoryIndex → DirectoryIndex)
      (edges : List (Pair (List UInt8) DirectoryIndex))
    : List (Pair (List UInt8) DirectoryIndex) =
  match edges {
    Nil ↦
      Cons
        (Pair (List UInt8) DirectoryIndex)
        (mk_pair (List UInt8) DirectoryIndex segment (update empty_directories))
        (Nil (Pair (List UInt8) DirectoryIndex));
    Cons edge rest ↦
      let
        first = pair_fst (List UInt8) DirectoryIndex edge;
        subtree = pair_snd (List UInt8) DirectoryIndex edge
      in
        match segment_eq segment first {
          True ↦
            Cons
              (Pair (List UInt8) DirectoryIndex)
              (mk_pair (List UInt8) DirectoryIndex first (update subtree))
              rest;
          False ↦
            Cons
              (Pair (List UInt8) DirectoryIndex)
              edge
              (update_directory_edge segment update rest)
        }
  }

fn insert_directory (path : Relative) (index : DirectoryIndex) : DirectoryIndex =
  match index {
    MkDirectoryIndex listed edges ↦
      match path {
        Nil ↦ MkDirectoryIndex True edges;
        Cons segment rest ↦
          MkDirectoryIndex listed (update_directory_edge segment (insert_directory rest) edges)
      }
  }

fn directory_index (listing : List Entry) : DirectoryIndex =
  match listing {
    Nil ↦ empty_directories;
    Cons entry rest ↦
      match entry {
        MkEntry path kind ↦
          match kind {
            EntryDirectory _ ↦ insert_directory path (directory_index rest);
            EntryFile _ ↦ directory_index rest;
            EntryOther ↦ directory_index rest
          }
      }
  }

fn directory_edge
      (segment : List UInt8) (edges : List (Pair (List UInt8) DirectoryIndex))
    : Option DirectoryIndex =
  match edges {
    Nil ↦ None DirectoryIndex;
    Cons edge rest ↦
      let
        first = pair_fst (List UInt8) DirectoryIndex edge;
        subtree = pair_snd (List UInt8) DirectoryIndex edge
      in
        match segment_eq segment first {
          True ↦ Some DirectoryIndex subtree;
          False ↦ directory_edge segment rest
        }
  }

fn check_directory_prefixes (path : Relative) (index : DirectoryIndex) : Bool =
  match path {
    Nil ↦ True;
    Cons segment rest ↦
      match rest {
        Nil ↦ True;
        Cons _ _ ↦
          match index {
            MkDirectoryIndex _ edges ↦
              match directory_edge segment edges {
                None ↦ False;
                Some child ↦
                  match child {
                    MkDirectoryIndex listed _ ↦
                      match listed {
                        False ↦ False;
                        True ↦ check_directory_prefixes rest child
                      }
                  }
              }
          }
      }
  }

pub fn under_directories (listing : List Entry) : Relative → Bool =
  let index = directory_index listing in λpath. check_directory_prefixes path index

pub fn accepted (excluded : List (List (List UInt8))) (listing : List Entry) : Entry → Bool =
  let listed =
    target_listed listing
  in
    λentry.
      bool_and
        (bool_not (is_other_entry entry))
        (bool_and (listed entry) (bool_not (excluded_path excluded (entry_path entry))))

pub fn held_path
      (excluded : List (List (List UInt8))) (source : List Entry)
    : List (List UInt8) → Bool =
  let listed =
    target_listed source
  in
    λpath.
      bool_and
        (bool_not (excluded_path excluded path))
        (any_entry
          (λentry.
            bool_and
              (bool_and (is_other_entry entry) (listed entry))
              (path_prefix (entry_path entry) path))
          source)

fn writable (excluded : List (List (List UInt8))) (source : List Entry) : Entry → Bool =
  let
    eligible = accepted excluded source;
    held = held_path excluded source
  in
    λentry. bool_and (eligible entry) (bool_not (held (entry_path entry)))

fn same_class (left : EntryKind) (right : EntryKind) : Bool =
  match left {
    EntryFile _ ↦
      match right {
        EntryFile _ ↦ True;
        EntryDirectory _ ↦ False;
        EntryOther ↦ False
      };
    EntryDirectory _ ↦
      match right {
        EntryFile _ ↦ False;
        EntryDirectory _ ↦ True;
        EntryOther ↦ False
      };
    EntryOther ↦ False
  }

fn kept_by (eligible : Entry → Bool) (listing : List Entry) (entry : Entry) : Bool =
  match entry {
    MkEntry path kind ↦
      any_entry
        (λcandidate.
          match candidate {
            MkEntry other other_kind ↦
              bool_and
                (eligible candidate)
                (bool_and (path_eq path other) (same_class kind other_kind))
          })
        listing
  }

fn deeper_first (left : Entry) (right : Entry) : Bool =
  leq_nat (length (List UInt8) (entry_path right)) (length (List UInt8) (entry_path left))

fn shallower_first (left : Entry) (right : Entry) : Bool =
  leq_nat (length (List UInt8) (entry_path left)) (length (List UInt8) (entry_path right))

fn prune_action (entry : Entry) : MirrorAction =
  match entry {
    MkEntry path kind ↦
      match kind {
        EntryDirectory _ ↦ PruneDirectory path;
        EntryFile _ ↦ PruneFile path;
        EntryOther ↦ RefuseEntry path
      }
  }

fn prune_entry
      (excluded : List (List (List UInt8))) (source : List Entry) (target : List Entry)
    : Entry → Bool =
  let
    eligible_source = accepted excluded source;
    listed_target = target_listed target;
    held = held_path excluded source
  in
    λentry.
      bool_and
        (listed_target entry)
        (bool_and
          (bool_not (is_other_entry entry))
          (bool_and
            (bool_not (held (entry_path entry)))
            (bool_not (kept_by eligible_source source entry))))

fn prunes
      (excluded : List (List (List UInt8))) (source : List Entry) (target : List Entry)
    : List MirrorAction =
  map
    Entry
    MirrorAction
    prune_action
    (sort Entry deeper_first (filter Entry (prune_entry excluded source target) target))

fn target_listed (target : List Entry) : Entry → Bool =
  let parents_listed =
    under_directories target
  in
    λentry. let path = entry_path entry in bool_and (path_confined path) (parents_listed path)

fn is_directory_entry (entry : Entry) : Bool =
  match entry {
    MkEntry _ kind ↦
      match kind {
        EntryDirectory _ ↦ True;
        EntryFile _ ↦ False;
        EntryOther ↦ False
      }
  }

fn is_file_entry (entry : Entry) : Bool =
  match entry {
    MkEntry _ kind ↦
      match kind {
        EntryFile _ ↦ True;
        EntryDirectory _ ↦ False;
        EntryOther ↦ False
      }
  }

fn is_other_entry (entry : Entry) : Bool =
  match entry {
    MkEntry _ kind ↦
      match kind {
        EntryOther ↦ True;
        EntryFile _ ↦ False;
        EntryDirectory _ ↦ False
      }
  }

fn directory_mode_action (entry : Entry) : MirrorAction =
  match entry {
    MkEntry path kind ↦
      match kind {
        EntryDirectory mode ↦ SetDirectoryMode path mode;
        EntryFile _ ↦ RefuseEntry path;
        EntryOther ↦ RefuseEntry path
      }
  }

fn mode_entry (excluded : List (List (List UInt8))) (source : List Entry) : Entry → Bool =
  let eligible =
    writable excluded source
  in
    λentry. bool_and (eligible entry) (is_directory_entry entry)

fn directory_modes
      (excluded : List (List (List UInt8))) (source : List Entry)
    : List MirrorAction =
  map
    Entry
    MirrorAction
    directory_mode_action
    (sort Entry deeper_first (filter Entry (mode_entry excluded source) source))

fn make_action (entry : Entry) : MirrorAction = MakeDirectory (entry_path entry)

fn copy_action (entry : Entry) : MirrorAction =
  match entry {
    MkEntry path kind ↦
      match kind {
        EntryFile mode ↦ CopyFile path mode;
        EntryDirectory _ ↦ RefuseEntry path;
        EntryOther ↦ RefuseEntry path
      }
  }

fn make_entry
      (excluded : List (List (List UInt8))) (source : List Entry) (target : List Entry)
    : Entry → Bool =
  let
    source_directory = mode_entry excluded source;
    target_listed_entry = target_listed target
  in
    λentry.
      bool_and (source_directory entry) (bool_not (kept_by target_listed_entry target entry))

fn makes
      (excluded : List (List (List UInt8))) (source : List Entry) (target : List Entry)
    : List MirrorAction =
  map
    Entry
    MirrorAction
    make_action
    (sort Entry shallower_first (filter Entry (make_entry excluded source target) source))

fn copy_entry (excluded : List (List (List UInt8))) (source : List Entry) : Entry → Bool =
  let eligible =
    writable excluded source
  in
    λentry. bool_and (eligible entry) (is_file_entry entry)

fn copies (excluded : List (List (List UInt8))) (source : List Entry) : List MirrorAction =
  map Entry MirrorAction copy_action (filter Entry (copy_entry excluded source) source)

fn refusal_entries (excluded : List (List (List UInt8))) (source : List Entry) : List Entry =
  let eligible =
    accepted excluded source
  in
    filter
      Entry
      (λentry.
        bool_and
          (bool_not (eligible entry))
          (bool_not (excluded_path excluded (entry_path entry))))
      source

fn refuse_action (entry : Entry) : MirrorAction = RefuseEntry (entry_path entry)

fn refusals (excluded : List (List (List UInt8))) (source : List Entry) : List MirrorAction =
  map Entry MirrorAction refuse_action (refusal_entries excluded source)

pub fn action_confined
      (source : List Entry) (target : List Entry) (action : MirrorAction)
    : Bool =
  match action {
    PruneFile path ↦ bool_and (path_confined path) (under_directories target path);
    PruneDirectory path ↦ bool_and (path_confined path) (under_directories target path);
    MakeDirectory path ↦ bool_and (path_confined path) (under_directories source path);
    CopyFile path _ ↦ bool_and (path_confined path) (under_directories source path);
    SetDirectoryMode path _ ↦ bool_and (path_confined path) (under_directories source path);
    RefuseEntry _ ↦ True
  }

fn all_actions (p : MirrorAction → Bool) (actions : List MirrorAction) : Bool =
  match actions {
    Nil ↦ True;
    Cons action rest ↦ bool_and (p action) (all_actions p rest)
  }

fn put
      (path : List (List UInt8)) (node : Option Node) (state : List (List UInt8) → Option Node)
    : List (List UInt8) → Option Node =
  λquery.
    match path_eq query path {
      True ↦ node;
      False ↦ state query
    }

pub fn apply_action
      (contents : List (List UInt8) → Bytes)
      (state : List (List UInt8) → Option Node)
      (action : MirrorAction)
    : List (List UInt8) → Option Node =
  match action {
    PruneFile path ↦ put path (None Node) state;
    PruneDirectory path ↦ put path (None Node) state;
    MakeDirectory path ↦ put path (Some Node (NodeDirectory (0 : Int))) state;
    SetDirectoryMode path mode ↦ put path (Some Node (NodeDirectory mode)) state;
    CopyFile path mode ↦ put path (Some Node (NodeFile (contents path) mode)) state;
    RefuseEntry _ ↦ state
  }

pub fn run_plan
      (contents : List (List UInt8) → Bytes)
      (actions : List MirrorAction)
      (state : List (List UInt8) → Option Node)
    : List (List UInt8) → Option Node =
  match actions {
    Nil ↦ state;
    Cons action rest ↦ run_plan contents rest (apply_action contents state action)
  }

fn entry_node (contents : List (List UInt8) → Bytes) (entry : Entry) : Option Node =
  match entry {
    MkEntry path kind ↦
      match kind {
        EntryFile mode ↦ Some Node (NodeFile (contents path) mode);
        EntryDirectory mode ↦ Some Node (NodeDirectory mode);
        EntryOther ↦ Some Node NodeOther
      }
  }

fn view_of
      (contents : List (List UInt8) → Bytes) (entries : List Entry) (query : List (List UInt8))
    : Option Node =
  match entries {
    Nil ↦ None Node;
    Cons entry rest ↦
      match path_eq query (entry_path entry) {
        True ↦ entry_node contents entry;
        False ↦ view_of contents rest query
      }
  }

pub fn accepted_view
      (contents : List (List UInt8) → Bytes)
      (excluded : List (List (List UInt8)))
      (listing : List Entry)
    : List (List UInt8) → Option Node =
  view_of contents (filter Entry (accepted excluded listing) listing)

fn path_absent (path : List (List UInt8)) (listing : List Entry) : Bool =
  bool_not (any_entry (λentry. path_eq path (entry_path entry)) listing)

pub fn distinct_paths (listing : List Entry) : Bool =
  match listing {
    Nil ↦ True;
    Cons entry rest ↦ bool_and (path_absent (entry_path entry) rest) (distinct_paths rest)
  }

pub fn target_clean (target : List Entry) : Bool =
  let listed =
    target_listed target
  in
    bool_not (any_entry (λentry. bool_and (listed entry) (is_other_entry entry)) target)

theorem all_actions_append
      (check : MirrorAction → Bool) (left : List MirrorAction) (right : List MirrorAction)
    : IsTrue (all_actions check left)
      → IsTrue (all_actions check right)
      → IsTrue (all_actions check (list_append MirrorAction left right)) =
  match left {
    Nil ↦ λleft_valid. λright_valid. right_valid;
    Cons action rest ↦
      λleft_valid.
        λright_valid.
          let
            head = check action;
            tail = all_actions check rest
          in
            (proof intro for bool_and)
              head
              (all_actions check (list_append MirrorAction rest right))
              ((proof left for bool_and) head tail left_valid)
              (all_actions_append
                check
                rest
                right
                ((proof right for bool_and) head tail left_valid)
                right_valid)
  }

theorem all_mapped
      (check : MirrorAction → Bool) (make : Entry → MirrorAction) (entries : List Entry)
    : ((entry : Entry) → list_elem Entry entry entries → IsTrue (check (make entry)))
      → IsTrue (all_actions check (map Entry MirrorAction make entries)) =
  match entries {
    Nil ↦ λvalid. Proved;
    Cons entry rest ↦
      λvalid.
        (proof intro for bool_and)
          (check (make entry))
          (all_actions check (map Entry MirrorAction make rest))
          (valid entry (list_elem_head Entry entry rest))
          (all_mapped
            check
            make
            rest
            (λitem. λmember. valid item (list_elem_later Entry item entry rest member)))
  }

theorem selected_entry
      (keep : Entry → Bool) (entries : List Entry) (entry : Entry)
    : list_elem Entry entry (filter Entry keep entries) → IsTrue (keep entry) =
  λselected.
    and_snd
      (list_elem Entry entry entries)
      (IsTrue (keep entry))
      (list_elem_filter_sound Entry keep entry entries selected)

theorem accepted_listed
      (excluded : List (List (List UInt8))) (source : List Entry) (entry : Entry)
    : IsTrue (accepted excluded source entry) → IsTrue (target_listed source entry) =
  λeligible.
    let
      listed = target_listed source entry;
      included = bool_not (excluded_path excluded (entry_path entry))
    in
      (proof left for bool_and)
        listed
        included
        ((proof right for bool_and)
          (bool_not (is_other_entry entry))
          (bool_and listed included)
          eligible)

theorem prune_confined
      (source : List Entry) (target : List Entry) (entry : Entry)
    : IsTrue (target_listed target entry)
      → IsTrue (action_confined source target (prune_action entry)) =
  match entry {
    MkEntry path kind ↦
      match kind {
        EntryFile _ ↦ λlisted. listed;
        EntryDirectory _ ↦ λlisted. listed;
        EntryOther ↦ λlisted. Proved
      }
  }

theorem copy_confined
      (source : List Entry) (target : List Entry) (entry : Entry)
    : IsTrue (target_listed source entry)
      → IsTrue (action_confined source target (copy_action entry)) =
  match entry {
    MkEntry path kind ↦
      match kind {
        EntryFile _ ↦ λlisted. listed;
        EntryDirectory _ ↦ λlisted. Proved;
        EntryOther ↦ λlisted. Proved
      }
  }

theorem mode_confined
      (source : List Entry) (target : List Entry) (entry : Entry)
    : IsTrue (target_listed source entry)
      → IsTrue (action_confined source target (directory_mode_action entry)) =
  match entry {
    MkEntry path kind ↦
      match kind {
        EntryFile _ ↦ λlisted. Proved;
        EntryDirectory _ ↦ λlisted. listed;
        EntryOther ↦ λlisted. Proved
      }
  }

theorem prunes_confined
      (excluded : List (List (List UInt8))) (source : List Entry) (target : List Entry)
    : IsTrue (all_actions (action_confined source target) (prunes excluded source target)) =
  let
    keep = prune_entry excluded source target;
    selected = filter Entry keep target
  in
    all_mapped
      (action_confined source target)
      prune_action
      (sort Entry deeper_first selected)
      (λentry.
        λmember.
          let pruned =
            selected_entry
              keep
              target
              entry
              ((proof member for sort) Entry deeper_first selected entry member)
          in
            prune_confined
              source
              target
              entry
              ((proof left for bool_and)
                (target_listed target entry)
                (prune_rest excluded source entry)
                pruned))

theorem makes_confined
      (excluded : List (List (List UInt8))) (source : List Entry) (target : List Entry)
    : IsTrue (all_actions (action_confined source target) (makes excluded source target)) =
  let
    keep = make_entry excluded source target;
    selected = filter Entry keep source
  in
    all_mapped
      (action_confined source target)
      make_action
      (sort Entry shallower_first selected)
      (λentry.
        λmember.
          let
            made =
              selected_entry
                keep
                source
                entry
                ((proof member for sort) Entry shallower_first selected entry member);
            directory =
              (proof left for bool_and)
                (mode_entry excluded source entry)
                (bool_not (kept_by (target_listed target) target entry))
                made
          in
            accepted_listed
              excluded
              source
              entry
              (writable_accepted
                excluded
                source
                entry
                ((proof left for bool_and)
                  (writable excluded source entry)
                  (is_directory_entry entry)
                  directory)))

theorem copies_confined
      (excluded : List (List (List UInt8))) (source : List Entry) (target : List Entry)
    : IsTrue (all_actions (action_confined source target) (copies excluded source)) =
  let keep =
    copy_entry excluded source
  in
    all_mapped
      (action_confined source target)
      copy_action
      (filter Entry keep source)
      (λentry.
        λmember.
          copy_confined
            source
            target
            entry
            (accepted_listed
              excluded
              source
              entry
              (writable_accepted
                excluded
                source
                entry
                ((proof left for bool_and)
                  (writable excluded source entry)
                  (is_file_entry entry)
                  (selected_entry keep source entry member)))))

theorem directory_modes_confined
      (excluded : List (List (List UInt8))) (source : List Entry) (target : List Entry)
    : IsTrue (all_actions (action_confined source target) (directory_modes excluded source)) =
  let
    keep = mode_entry excluded source;
    selected = filter Entry keep source
  in
    all_mapped
      (action_confined source target)
      directory_mode_action
      (sort Entry deeper_first selected)
      (λentry.
        λmember.
          mode_confined
            source
            target
            entry
            (accepted_listed
              excluded
              source
              entry
              (writable_accepted
                excluded
                source
                entry
                ((proof left for bool_and)
                  (writable excluded source entry)
                  (is_directory_entry entry)
                  (selected_entry
                    keep
                    source
                    entry
                    ((proof member for sort) Entry deeper_first selected entry member))))))

theorem confined_valid
      (path : List (List UInt8))
    : IsTrue (path_confined path) → IsTrue (path_valid (MkPath False path)) =
  match path {
    Nil ↦ λconfined. absurd confined;
    Cons segment rest ↦
      let whole =
        Cons (List UInt8) segment rest
      in
        (proof left for bool_and) (path_valid (MkPath False whole)) (ordinary_segments whole)
  }

theorem confined_ordinary
      (path : List (List UInt8))
    : IsTrue (path_confined path) → IsTrue (ordinary_segments path) =
  match path {
    Nil ↦ λconfined. absurd confined;
    Cons segment rest ↦
      let whole =
        Cons (List UInt8) segment rest
      in
        (proof right for bool_and) (path_valid (MkPath False whole)) (ordinary_segments whole)
  }

theorem ordinary_append
      (left : List (List UInt8)) (right : List (List UInt8))
    : IsTrue (ordinary_segments left)
      → IsTrue (ordinary_segments right)
      → IsTrue (ordinary_segments (list_append (List UInt8) left right)) =
  match left {
    Nil ↦ λleft_ordinary. λright_ordinary. right_ordinary;
    Cons segment rest ↦
      λleft_ordinary.
        λright_ordinary.
          let
            head = ordinary_segment segment;
            tail = ordinary_segments rest
          in
            (proof intro for bool_and)
              head
              (ordinary_segments (list_append (List UInt8) rest right))
              ((proof left for bool_and) head tail left_ordinary)
              (ordinary_append
                rest
                right
                ((proof right for bool_and) head tail left_ordinary)
                right_ordinary)
  }

const Contents : Type = List (List UInt8) → Bytes

const State : Type = List (List UInt8) → Option Node

theorem run_plan_append
      (contents : Contents)
      (left : List MirrorAction)
      (right : List MirrorAction)
      (state : State)
      (query : List (List UInt8))
    : Equal
        (Option Node)
        (run_plan contents (list_append MirrorAction left right) state query)
        (run_plan contents right (run_plan contents left state) query) =
  match left {
    Nil ↦ Refl;
    Cons action rest ↦
      run_plan_append contents rest right (apply_action contents state action) query
  }

const Relative : Type = List (List UInt8)

const path_dec : DecEq Relative =
  DecEq_instance_List (List UInt8) (DecEq_instance_List UInt8 DecEq_instance_UInt8)

theorem path_same
      (left : Relative) (right : Relative)
    : IsTrue (path_eq left right) → Equal Relative left right =
  path_dec.sound left right

theorem path_matches
      (left : Relative) (right : Relative)
    : Equal Relative left right → IsTrue (path_eq left right) =
  path_dec.complete left right

theorem any_entry_present
      (test : Entry → Bool) (entries : List Entry) (found : Entry)
    : list_elem Entry found entries → IsTrue (test found) → IsTrue (any_entry test entries) =
  match entries {
    Nil ↦ λmember. λholds. absurd member;
    Cons entry rest ↦
      λmember.
        λholds.
          elim_trunc
            (IsTrue (any_entry test (Cons Entry entry rest)))
            (λwhere_found.
              match where_found {
                Inl same ↦
                  any_head
                    (test entry)
                    (any_entry test rest)
                    (J (λactual _. IsTrue (test actual)) holds same);
                Inr later ↦
                  any_tail
                    (test entry)
                    (any_entry test rest)
                    (any_entry_present test rest found later holds)
              })
            member
  }

theorem any_head (head : Bool) (tail : Bool) : IsTrue head → IsTrue (bool_or head tail) =
  match head {
    True ↦ λholds. Proved;
    False ↦ λholds. absurd holds
  }

theorem any_tail (head : Bool) (tail : Bool) : IsTrue tail → IsTrue (bool_or head tail) =
  match head {
    True ↦ λholds. Proved;
    False ↦ λholds. holds
  }

theorem not_true (flag : Bool) : IsTrue (bool_not flag) → IsTrue flag → Bottom =
  match flag {
    True ↦ λnot_flag. λyes. absurd not_flag;
    False ↦ λnot_flag. λyes. absurd yes
  }

theorem not_intro (flag : Bool) : (IsTrue flag → Bottom) → IsTrue (bool_not flag) =
  match flag {
    True ↦ λnot_flag. absurd (not_flag Proved);
    False ↦ λnot_flag. Proved
  }

theorem unique_entry_path
      (entries : List Entry) (left : Entry) (right : Entry)
    : IsTrue (distinct_paths entries)
      → list_elem Entry left entries
      → list_elem Entry right entries
      → Equal Relative (entry_path left) (entry_path right)
      → Equal Entry left right =
  match entries {
    Nil ↦ λdistinct. λin_left. λin_right. λsame_path. absurd in_left;
    Cons entry rest ↦
      λdistinct.
        λin_left.
          λin_right.
            λsame_path.
              let
                absent = path_absent (entry_path entry) rest;
                tail_unique = (proof right for bool_and) absent (distinct_paths rest) distinct;
                head_absent = (proof left for bool_and) absent (distinct_paths rest) distinct;
                goal = Equal Entry left right
              in
                elim_trunc
                  goal
                  (λwhere_left.
                    elim_trunc
                      goal
                      (λwhere_right.
                        match where_left {
                          Inl same_left ↦
                            match where_right {
                              Inl same_right ↦
                                trans
                                  Entry
                                  left
                                  entry
                                  right
                                  same_left
                                  (sym Entry right entry same_right);
                              Inr tail_right ↦
                                absurd
                                  (absent_conflict
                                    entry
                                    rest
                                    right
                                    head_absent
                                    tail_right
                                    (J
                                      (λactual _.
                                        Equal Relative (entry_path actual) (entry_path right))
                                      same_path
                                      same_left))
                            };
                          Inr tail_left ↦
                            match where_right {
                              Inl same_right ↦
                                absurd
                                  (absent_conflict
                                    entry
                                    rest
                                    left
                                    head_absent
                                    tail_left
                                    (J
                                      (λactual _.
                                        Equal Relative (entry_path actual) (entry_path left))
                                      (sym
                                        Relative
                                        (entry_path left)
                                        (entry_path right)
                                        same_path)
                                      same_right));
                              Inr tail_right ↦
                                unique_entry_path
                                  rest
                                  left
                                  right
                                  tail_unique
                                  tail_left
                                  tail_right
                                  same_path
                            }
                        })
                      in_right)
                  in_left
  }

theorem absent_conflict
      (head : Entry) (rest : List Entry) (found : Entry)
    : IsTrue (path_absent (entry_path head) rest)
      → list_elem Entry found rest
      → Equal Relative (entry_path head) (entry_path found)
      → Bottom =
  λabsent.
    λmember.
      λsame.
        let test : Entry → Bool =
          λentry. path_eq (entry_path head) (entry_path entry)
        in
          not_true
            (any_entry test rest)
            absent
            (any_entry_present
              test
              rest
              found
              member
              (path_matches (entry_path head) (entry_path found) same))

fn NoMatch (query : Relative) (entries : List Entry) : Prop =
  (entry : Entry)
    → list_elem Entry entry entries → IsTrue
    (path_eq query (entry_path entry))
    → Bottom

theorem with_view
      (contents : Contents) (entries : List Entry) (query : Relative) (goal : Prop)
    : (NoMatch
        query
        entries
        → Equal
        (Option Node)
        (view_of contents entries query)
        (None Node)
        → goal)
      → ((entry : Entry)
          → list_elem
          Entry
          entry
          entries
          → IsTrue
          (path_eq query (entry_path entry))
          → Equal
          (Option Node)
          (view_of contents entries query)
          (entry_node contents entry)
          → goal)
      → goal =
  match entries {
    Nil ↦ λmissing. λfound. missing (λentry. λmember. λmatched. absurd member) Proved;
    Cons head rest ↦
      match path_eq query (entry_path head) eqn : comparison {
        True ↦
          λmissing.
            λfound.
              found
                head
                (list_elem_head Entry head rest)
                comparison
                (view_head contents head rest query comparison);
        False ↦
          λmissing.
            λfound.
              with_view
                contents
                rest
                query
                goal
                (λno_tail.
                  λempty.
                    missing
                      (no_matching_cons query head rest comparison no_tail)
                      (trans
                        (Option Node)
                        (view_of contents (Cons Entry head rest) query)
                        (view_of contents rest query)
                        (None Node)
                        (view_tail contents head rest query comparison)
                        empty))
                (λentry.
                  λmember.
                    λmatches_query.
                      λobserved.
                        found
                          entry
                          (list_elem_later Entry entry head rest member)
                          matches_query
                          (trans
                            (Option Node)
                            (view_of contents (Cons Entry head rest) query)
                            (view_of contents rest query)
                            (entry_node contents entry)
                            (view_tail contents head rest query comparison)
                            observed))
      }
  }

theorem view_head
      (contents : Contents) (head : Entry) (rest : List Entry) (query : Relative)
    : IsTrue (path_eq query (entry_path head))
      → Equal
        (Option Node)
        (view_of contents (Cons Entry head rest) query)
        (entry_node contents head) =
  cong
    Bool
    (Option Node)
    (path_eq query (entry_path head))
    True
    (λmatches_query.
      match matches_query {
        True ↦ entry_node contents head;
        False ↦ view_of contents rest query
      })

theorem view_tail
      (contents : Contents) (head : Entry) (rest : List Entry) (query : Relative)
    : Equal Bool (path_eq query (entry_path head)) False
      → Equal
        (Option Node)
        (view_of contents (Cons Entry head rest) query)
        (view_of contents rest query) =
  cong
    Bool
    (Option Node)
    (path_eq query (entry_path head))
    False
    (λmatches_query.
      match matches_query {
        True ↦ entry_node contents head;
        False ↦ view_of contents rest query
      })

theorem no_matching_cons
      (query : Relative)
      (head : Entry)
      (rest : List Entry)
      (unequal : Equal Bool (path_eq query (entry_path head)) False)
      (no_tail : NoMatch query rest)
    : (entry : Entry)
      → list_elem Entry entry (Cons Entry head rest)
      → IsTrue (path_eq query (entry_path entry))
      → Bottom =
  λentry.
    λmember.
      λmatches_query.
        no_matching_position query head rest unequal no_tail entry matches_query Bottom member

theorem no_matching_position
      (query : Relative)
      (head : Entry)
      (rest : List Entry)
      (unequal : Equal Bool (path_eq query (entry_path head)) False)
      (no_tail : NoMatch query rest)
      (entry : Entry)
      (matched : IsTrue (path_eq query (entry_path entry)))
      (goal : Prop)
    : list_elem Entry entry (Cons Entry head rest) → goal =
  λmember.
    elim_trunc
      goal
      (λposition.
        match position {
          Inl same ↦
            let head_matches : IsTrue (path_eq query (entry_path head)) =
              J (λactual _. IsTrue (path_eq query (entry_path actual))) matched same
            in
              absurd
                (trans
                  Bool
                  False
                  (path_eq query (entry_path head))
                  True
                  (sym Bool (path_eq query (entry_path head)) False unequal)
                  head_matches);
          Inr later ↦ absurd (no_tail entry later matched)
        })
      member

theorem run_map_invariant
      (contents : Contents)
      (action : Entry → MirrorAction)
      (entries : List Entry)
      (query : Relative)
      (invariant : Option Node → Prop)
    : ((entry : Entry)
        → list_elem
        Entry
        entry
        entries
        → (state : State)
        → invariant
        (state query)
        → invariant
        (apply_action contents state (action entry) query))
      → (state : State)
      → invariant (state query)
      → invariant (run_plan contents (map Entry MirrorAction action entries) state query) =
  match entries {
    Nil ↦ λstep. λstate. λinitial. initial;
    Cons entry rest ↦
      λstep.
        λstate.
          λinitial.
            run_map_invariant
              contents
              action
              rest
              query
              invariant
              (λnext. λmember. step next (list_elem_later Entry next entry rest member))
              (apply_action contents state (action entry))
              (step entry (list_elem_head Entry entry rest) state initial)
  }

theorem run_map_writes
      (contents : Contents)
      (action : Entry → MirrorAction)
      (entries : List Entry)
      (query : Relative)
      (node : Option Node)
      (writer : Entry)
      (writes_node : (state : State)
        → Equal
        (Option Node)
        (apply_action contents state (action writer) query)
        node)
    : ((entry : Entry)
        → list_elem
        Entry
        entry
        entries
        → (state : State)
        → Equal
        (Option Node)
        (state query)
        node
        → Equal
        (Option Node)
        (apply_action contents state (action entry) query)
        node)
      → (state : State)
      → list_elem Entry writer entries
      → Equal
        (Option Node)
        (run_plan contents (map Entry MirrorAction action entries) state query)
        node =
  match entries {
    Nil ↦ λkeep. λstate. λmember. absurd member;
    Cons entry rest ↦
      λkeep.
        λstate.
          λmember.
            let
              after = apply_action contents state (action entry);
              goal =
                Equal
                  (Option Node)
                  (run_plan contents (map Entry MirrorAction action rest) after query)
                  node
            in
              elim_trunc
                goal
                (λposition.
                  match position {
                    Inl same ↦
                      run_map_invariant
                        contents
                        action
                        rest
                        query
                        (λcurrent. Equal (Option Node) current node)
                        (λnext. λhere. keep next (list_elem_later Entry next entry rest here))
                        after
                        (J
                          (λactual _.
                            Equal
                              (Option Node)
                              (apply_action contents state (action actual) query)
                              node)
                          (writes_node state)
                          same);
                    Inr later ↦
                      run_map_writes
                        contents
                        action
                        rest
                        query
                        node
                        writer
                        writes_node
                        (λnext. λhere. keep next (list_elem_later Entry next entry rest here))
                        after
                        later
                  })
                member
  }

fn action_path (action : MirrorAction) : Relative =
  match action {
    PruneFile path ↦ path;
    PruneDirectory path ↦ path;
    MakeDirectory path ↦ path;
    CopyFile path _ ↦ path;
    SetDirectoryMode path _ ↦ path;
    RefuseEntry path ↦ path
  }

theorem put_matches
      (query : Relative) (path : Relative) (node : Option Node) (state : State)
    : IsTrue (path_eq query path) → Equal (Option Node) (put path node state query) node =
  cong
    Bool
    (Option Node)
    (path_eq query path)
    True
    (λsame.
      match same {
        True ↦ node;
        False ↦ state query
      })

theorem put_misses
      (query : Relative) (path : Relative) (node : Option Node) (state : State)
    : Equal Bool (path_eq query path) False
      → Equal (Option Node) (put path node state query) (state query) =
  cong
    Bool
    (Option Node)
    (path_eq query path)
    False
    (λsame.
      match same {
        True ↦ node;
        False ↦ state query
      })

theorem apply_misses
      (contents : Contents) (state : State) (query : Relative) (action : MirrorAction)
    : Equal Bool (path_eq query (action_path action)) False
      → Equal (Option Node) (apply_action contents state action query) (state query) =
  match action {
    PruneFile path ↦ put_misses query path (None Node) state;
    PruneDirectory path ↦ put_misses query path (None Node) state;
    MakeDirectory path ↦ put_misses query path (Some Node (NodeDirectory (0 : Int))) state;
    CopyFile path mode ↦
      put_misses query path (Some Node (NodeFile (contents path) mode)) state;
    SetDirectoryMode path mode ↦ put_misses query path (Some Node (NodeDirectory mode)) state;
    RefuseEntry path ↦ λmiss. Refl
  }

theorem lookup_path_transport
      (make : Entry → MirrorAction)
      (entry : Entry)
      (query : Relative)
      (same_path : Equal Relative (action_path (make entry)) (entry_path entry))
    : IsTrue (path_eq query (action_path (make entry)))
      → IsTrue (path_eq query (entry_path entry)) =
  λhit. J (λpath _. IsTrue (path_eq query path)) hit same_path

theorem run_phase_misses
      (contents : Contents)
      (make : Entry → MirrorAction)
      (entries : List Entry)
      (query : Relative)
      (state : State)
      (same_path : (entry : Entry)
        → Equal
        Relative
        (action_path (make entry))
        (entry_path entry))
      (missing : NoMatch query entries)
    : Equal
        (Option Node)
        (run_plan contents (map Entry MirrorAction make entries) state query)
        (state query) =
  let initial =
    state query
  in
    run_map_invariant
      contents
      make
      entries
      query
      (λcurrent. Equal (Option Node) current initial)
      (phase_miss_step contents make entries query initial same_path missing)
      state
      (node_refl initial)

theorem phase_miss_step
      (contents : Contents)
      (make : Entry → MirrorAction)
      (entries : List Entry)
      (query : Relative)
      (initial : Option Node)
      (same_path : (entry : Entry)
        → Equal
        Relative
        (action_path (make entry))
        (entry_path entry))
      (missing : NoMatch query entries)
      (entry : Entry)
      (member : list_elem Entry entry entries)
      (before : State)
    : Equal (Option Node) (before query) initial
      → Equal (Option Node) (apply_action contents before (make entry) query) initial =
  λunchanged.
    let
      action = make entry;
      matches_query = path_eq query (action_path action);
      misses : Equal Bool matches_query False =
        bool_false_of_not_true
          matches_query
          (λhit.
            missing entry member (lookup_path_transport make entry query (same_path entry) hit))
    in
      trans
        (Option Node)
        (apply_action contents before action query)
        (before query)
        initial
        (apply_misses contents before query action misses)
        unchanged

theorem node_refl (node : Option Node) : Equal (Option Node) node node = Refl

theorem make_path
      (entry : Entry)
    : Equal Relative (action_path (make_action entry)) (entry_path entry) =
  Refl

theorem copy_path
      (entry : Entry)
    : Equal Relative (action_path (copy_action entry)) (entry_path entry) =
  match entry {
    MkEntry path kind ↦
      match kind {
        EntryFile _ ↦ Refl;
        EntryDirectory _ ↦ Refl;
        EntryOther ↦ Refl
      }
  }

theorem mode_path
      (entry : Entry)
    : Equal Relative (action_path (directory_mode_action entry)) (entry_path entry) =
  match entry {
    MkEntry path kind ↦
      match kind {
        EntryFile _ ↦ Refl;
        EntryDirectory _ ↦ Refl;
        EntryOther ↦ Refl
      }
  }

theorem copy_writes
      (contents : Contents) (entry : Entry) (query : Relative) (state : State)
    : IsTrue (is_file_entry entry)
      → IsTrue (path_eq query (entry_path entry))
      → Equal
        (Option Node)
        (apply_action contents state (copy_action entry) query)
        (entry_node contents entry) =
  match entry {
    MkEntry path kind ↦
      match kind {
        EntryFile mode ↦
          λfile. put_matches query path (Some Node (NodeFile (contents path) mode)) state;
        EntryDirectory _ ↦ λfile. λhit. absurd file;
        EntryOther ↦ λfile. λhit. absurd file
      }
  }

theorem mode_writes
      (contents : Contents) (entry : Entry) (query : Relative) (state : State)
    : IsTrue (is_directory_entry entry)
      → IsTrue (path_eq query (entry_path entry))
      → Equal
        (Option Node)
        (apply_action contents state (directory_mode_action entry) query)
        (entry_node contents entry) =
  match entry {
    MkEntry path kind ↦
      match kind {
        EntryDirectory mode ↦
          λdirectory. put_matches query path (Some Node (NodeDirectory mode)) state;
        EntryFile _ ↦ λdirectory. λhit. absurd directory;
        EntryOther ↦ λdirectory. λhit. absurd directory
      }
  }

theorem prune_path
      (entry : Entry)
    : Equal Relative (action_path (prune_action entry)) (entry_path entry) =
  match entry {
    MkEntry path kind ↦
      match kind {
        EntryFile _ ↦ Refl;
        EntryDirectory _ ↦ Refl;
        EntryOther ↦ Refl
      }
  }

theorem prune_writes
      (contents : Contents) (entry : Entry) (query : Relative) (state : State)
    : IsTrue (bool_not (is_other_entry entry))
      → IsTrue (path_eq query (entry_path entry))
      → Equal
        (Option Node)
        (apply_action contents state (prune_action entry) query)
        (None Node) =
  match entry {
    MkEntry path kind ↦
      match kind {
        EntryFile _ ↦ λregular. put_matches query path (None Node) state;
        EntryDirectory _ ↦ λregular. put_matches query path (None Node) state;
        EntryOther ↦ λregular. λhit. absurd regular
      }
  }

theorem query_entries_equal
      (entries : List Entry)
      (query : Relative)
      (left : Entry)
      (right : Entry)
      (distinct : IsTrue (distinct_paths entries))
      (in_left : list_elem Entry left entries)
      (in_right : list_elem Entry right entries)
    : IsTrue (path_eq query (entry_path left))
      → IsTrue (path_eq query (entry_path right))
      → Equal Entry left right =
  λleft_hits.
    λright_hits.
      let
        left_path = entry_path left;
        right_path = entry_path right
      in
        unique_entry_path
          entries
          left
          right
          distinct
          in_left
          in_right
          (trans
            Relative
            left_path
            query
            right_path
            (sym Relative query left_path (path_same query left_path left_hits))
            (path_same query right_path right_hits))

theorem run_phase_exact
      (contents : Contents)
      (make : Entry → MirrorAction)
      (entries : List Entry)
      (listing : List Entry)
      (query : Relative)
      (state : State)
      (writer : Entry)
      (node : Option Node)
      (same_path : (entry : Entry)
        → Equal
        Relative
        (action_path (make entry))
        (entry_path entry))
      (in_listing : (entry : Entry)
        → list_elem
        Entry
        entry
        entries
        → list_elem
        Entry
        entry
        listing)
      (distinct : IsTrue (distinct_paths listing))
      (hit : IsTrue (path_eq query (entry_path writer)))
      (selected : list_elem Entry writer entries)
      (writes : (before : State)
        → Equal
        (Option Node)
        (apply_action contents before (make writer) query)
        node)
    : Equal
        (Option Node)
        (run_plan contents (map Entry MirrorAction make entries) state query)
        node =
  run_map_writes
    contents
    make
    entries
    query
    node
    writer
    writes
    (phase_exact_step
      contents
      make
      entries
      listing
      query
      writer
      node
      same_path
      in_listing
      distinct
      hit
      selected
      writes)
    state
    selected

theorem phase_exact_step
      (contents : Contents)
      (make : Entry → MirrorAction)
      (entries : List Entry)
      (listing : List Entry)
      (query : Relative)
      (writer : Entry)
      (node : Option Node)
      (same_path : (entry : Entry)
        → Equal
        Relative
        (action_path (make entry))
        (entry_path entry))
      (in_listing : (entry : Entry)
        → list_elem
        Entry
        entry
        entries
        → list_elem
        Entry
        entry
        listing)
      (distinct : IsTrue (distinct_paths listing))
      (hit : IsTrue (path_eq query (entry_path writer)))
      (selected : list_elem Entry writer entries)
      (writes : (before : State)
        → Equal
        (Option Node)
        (apply_action contents before (make writer) query)
        node)
      (entry : Entry)
      (member : list_elem Entry entry entries)
      (before : State)
    : Equal (Option Node) (before query) node
      → Equal (Option Node) (apply_action contents before (make entry) query) node =
  match path_eq query (action_path (make entry)) eqn : comparison {
    True ↦
      λcurrent.
        let same =
          query_entries_equal
            listing
            query
            writer
            entry
            distinct
            (in_listing writer selected)
            (in_listing entry member)
            hit
            (lookup_path_transport make entry query (same_path entry) comparison)
        in
          J
            (λactual _.
              Equal (Option Node) (apply_action contents before (make actual) query) node)
            (writes before)
            same;
    False ↦
      λcurrent.
        trans
          (Option Node)
          (apply_action contents before (make entry) query)
          (before query)
          node
          (apply_misses contents before query (make entry) comparison)
          current
  }

theorem from_filter
      (keep : Entry → Bool) (listing : List Entry) (entry : Entry)
    : list_elem Entry entry (filter Entry keep listing) → list_elem Entry entry listing =
  λselected.
    and_fst
      (list_elem Entry entry listing)
      (IsTrue (keep entry))
      (list_elem_filter_sound Entry keep entry listing selected)

theorem from_sorted_filter
      (order : Entry → Entry → Bool)
      (keep : Entry → Bool)
      (listing : List Entry)
      (entry : Entry)
    : list_elem Entry entry (sort Entry order (filter Entry keep listing))
      → list_elem Entry entry listing =
  λselected.
    from_filter
      keep
      listing
      entry
      ((proof member for sort) Entry order (filter Entry keep listing) entry selected)

theorem into_sorted_filter
      (order : Entry → Entry → Bool)
      (keep : Entry → Bool)
      (listing : List Entry)
      (entry : Entry)
    : list_elem Entry entry listing
      → IsTrue (keep entry)
      → list_elem Entry entry (sort Entry order (filter Entry keep listing)) =
  λmember.
    λkept.
      (proof member_complete for sort)
        Entry
        order
        (filter Entry keep listing)
        entry
        (list_elem_filter_complete Entry keep entry listing member kept)

theorem any_entry_none
      (test : Entry → Bool) (entries : List Entry)
    : ((entry : Entry) → list_elem Entry entry entries → IsTrue (test entry) → Bottom)
      → IsTrue (bool_not (any_entry test entries)) =
  match entries {
    Nil ↦ λreject. Proved;
    Cons entry rest ↦
      λreject.
        let
          no_head = not_intro (test entry) (reject entry (list_elem_head Entry entry rest));
          no_tail =
            any_entry_none
              test
              rest
              (λnext. λmember. reject next (list_elem_later Entry next entry rest member))
        in
          neither (test entry) (any_entry test rest) no_head no_tail
  }

theorem neither
      (head : Bool) (tail : Bool)
    : IsTrue (bool_not head) → IsTrue (bool_not tail) → IsTrue (bool_not (bool_or head tail)) =
  match head {
    True ↦ λno_head. λno_tail. no_head;
    False ↦ λno_head. λno_tail. no_tail
  }

theorem no_accepted_entry
      (excluded : List Relative)
      (source : List Entry)
      (query : Relative)
      (missing : NoMatch query (filter Entry (accepted excluded source) source))
      (entry : Entry)
      (member : list_elem Entry entry source)
    : IsTrue (accepted excluded source entry)
      → IsTrue (path_eq query (entry_path entry))
      → Bottom =
  λeligible.
    λhit.
      missing
        entry
        (list_elem_filter_complete
          Entry
          (accepted excluded source)
          entry
          source
          member
          eligible)
        hit

theorem no_kept_target
      (excluded : List Relative)
      (source : List Entry)
      (query : Relative)
      (entry : Entry)
      (missing : NoMatch query (filter Entry (accepted excluded source) source))
    : IsTrue (path_eq query (entry_path entry))
      → IsTrue (bool_not (kept_by (accepted excluded source) source entry)) =
  match entry {
    MkEntry path kind ↦
      λhit.
        any_entry_none
          (keep_candidate excluded source path kind)
          source
          (reject_keep_candidate excluded source query path kind missing hit)
  }

fn keep_candidate
      (excluded : List Relative)
      (source : List Entry)
      (path : Relative)
      (kind : EntryKind)
      (candidate : Entry)
    : Bool =
  match candidate {
    MkEntry other other_kind ↦
      bool_and
        (accepted excluded source candidate)
        (bool_and (path_eq path other) (same_class kind other_kind))
  }

theorem reject_keep_candidate
      (excluded : List Relative)
      (source : List Entry)
      (query : Relative)
      (path : Relative)
      (kind : EntryKind)
      (missing : NoMatch query (filter Entry (accepted excluded source) source))
      (hit : IsTrue (path_eq query path))
      (candidate : Entry)
    : list_elem Entry candidate source
      → IsTrue (keep_candidate excluded source path kind candidate)
      → Bottom =
  match candidate {
    MkEntry other other_kind ↦
      λmember.
        λkeep.
          let
            source_entry = MkEntry other other_kind;
            eligible = accepted excluded source source_entry;
            same_path = path_eq path other;
            same_kind = same_class kind other_kind;
            candidate_hit =
              (proof left for bool_and)
                same_path
                same_kind
                ((proof right for bool_and) eligible (bool_and same_path same_kind) keep);
            equal_queries =
              trans
                Relative
                query
                path
                other
                (path_same query path hit)
                (path_same path other candidate_hit)
          in
            no_accepted_entry
              excluded
              source
              query
              missing
              source_entry
              member
              ((proof left for bool_and) eligible (bool_and same_path same_kind) keep)
              (path_matches query other equal_queries)
  }

theorem listed_target_regular
      (target : List Entry)
      (entry : Entry)
      (clean : IsTrue (target_clean target))
      (member : list_elem Entry entry target)
      (listed : IsTrue (target_listed target entry))
    : IsTrue (bool_not (is_other_entry entry)) =
  let unclean : Entry → Bool =
    λitem. bool_and (target_listed target item) (is_other_entry item)
  in
    not_intro
      (is_other_entry entry)
      (λother.
        not_true
          (any_entry unclean target)
          clean
          (any_entry_present
            unclean
            target
            entry
            member
            ((proof intro for bool_and)
              (target_listed target entry)
              (is_other_entry entry)
              listed
              other)))

theorem prune_when_absent
      (excluded : List Relative)
      (source : List Entry)
      (target : List Entry)
      (query : Relative)
      (entry : Entry)
      (clean : IsTrue (target_clean target))
      (member : list_elem Entry entry target)
      (listed : IsTrue (target_listed target entry))
      (hit : IsTrue (path_eq query (entry_path entry)))
      (missing : NoMatch query (filter Entry (accepted excluded source) source))
      (outside : IsTrue (bool_not (held_path excluded source (entry_path entry))))
    : IsTrue (prune_entry excluded source target entry) =
  let
    regular = bool_not (is_other_entry entry);
    unheld = bool_not (held_path excluded source (entry_path entry));
    absent = bool_not (kept_by (accepted excluded source) source entry)
  in
    (proof intro for bool_and)
      (target_listed target entry)
      (bool_and regular (bool_and unheld absent))
      listed
      ((proof intro for bool_and)
        regular
        (bool_and unheld absent)
        (listed_target_regular target entry clean member listed)
        ((proof intro for bool_and)
          unheld
          absent
          outside
          (no_kept_target excluded source query entry missing hit)))

theorem grouped_plan
      (contents : Contents)
      (prune : List MirrorAction)
      (make : List MirrorAction)
      (copy : List MirrorAction)
      (mode : List MirrorAction)
      (refuse : List MirrorAction)
      (initial : State)
      (query : Relative)
    : Equal
        (Option Node)
        (run_plan
          contents
          (list_append
            MirrorAction
            prune
            (list_append
              MirrorAction
              make
              (list_append MirrorAction copy (list_append MirrorAction mode refuse))))
          initial
          query)
        (run_plan
          contents
          refuse
          (run_plan
            contents
            mode
            (run_plan contents copy (run_plan contents make (run_plan contents prune initial))))
          query) =
  let
    finishing = list_append MirrorAction mode refuse;
    copying = list_append MirrorAction copy finishing;
    building = list_append MirrorAction make copying;
    pruned = run_plan contents prune initial;
    made = run_plan contents make pruned;
    copied = run_plan contents copy made;
    final = run_plan contents refuse (run_plan contents mode copied) query
  in
    trans
      (Option Node)
      (run_plan contents (list_append MirrorAction prune building) initial query)
      (run_plan contents building pruned query)
      final
      (run_plan_append contents prune building initial query)
      (trans
        (Option Node)
        (run_plan contents building pruned query)
        (run_plan contents copying made query)
        final
        (run_plan_append contents make copying pruned query)
        (trans
          (Option Node)
          (run_plan contents copying made query)
          (run_plan contents finishing copied query)
          final
          (run_plan_append contents copy finishing made query)
          (run_plan_append contents mode refuse copied query)))

theorem refuse_unchanged
      (contents : Contents) (entries : List Entry) (before : State) (query : Relative)
    : Equal
        (Option Node)
        (run_plan contents (map Entry MirrorAction refuse_action entries) before query)
        (before query) =
  match entries {
    Nil ↦ Refl;
    Cons entry rest ↦ refuse_unchanged contents rest before query
  }

fn mode_selection (excluded : List Relative) (source : List Entry) : List Entry =
  sort Entry deeper_first (filter Entry (mode_entry excluded source) source)

fn make_selection
      (excluded : List Relative) (source : List Entry) (target : List Entry)
    : List Entry =
  sort Entry shallower_first (filter Entry (make_entry excluded source target) source)

fn copy_selection (excluded : List Relative) (source : List Entry) : List Entry =
  filter Entry (copy_entry excluded source) source

fn prune_selection
      (excluded : List Relative) (source : List Entry) (target : List Entry)
    : List Entry =
  sort Entry deeper_first (filter Entry (prune_entry excluded source target) target)

theorem mode_absent
      (excluded : List Relative)
      (source : List Entry)
      (query : Relative)
      (missing : NoMatch query (filter Entry (accepted excluded source) source))
      (entry : Entry)
      (member : list_elem Entry entry (mode_selection excluded source))
    : IsTrue (path_eq query (entry_path entry)) → Bottom =
  let
    keep = mode_entry excluded source;
    selected =
      (proof member for sort) Entry deeper_first (filter Entry keep source) entry member;
    eligible =
      writable_accepted
        excluded
        source
        entry
        ((proof left for bool_and)
          (writable excluded source entry)
          (is_directory_entry entry)
          (selected_entry keep source entry selected))
  in
    no_accepted_entry
      excluded
      source
      query
      missing
      entry
      (from_filter keep source entry selected)
      eligible

theorem make_absent
      (excluded : List Relative)
      (source : List Entry)
      (target : List Entry)
      (query : Relative)
      (missing : NoMatch query (filter Entry (accepted excluded source) source))
      (entry : Entry)
      (member : list_elem Entry entry (make_selection excluded source target))
    : IsTrue (path_eq query (entry_path entry)) → Bottom =
  let
    keep = make_entry excluded source target;
    selected =
      (proof member for sort) Entry shallower_first (filter Entry keep source) entry member;
    directory =
      (proof left for bool_and)
        (mode_entry excluded source entry)
        (bool_not (kept_by (target_listed target) target entry))
        (selected_entry keep source entry selected);
    eligible =
      writable_accepted
        excluded
        source
        entry
        ((proof left for bool_and)
          (writable excluded source entry)
          (is_directory_entry entry)
          directory)
  in
    no_accepted_entry
      excluded
      source
      query
      missing
      entry
      (from_filter keep source entry selected)
      eligible

theorem copy_absent
      (excluded : List Relative)
      (source : List Entry)
      (query : Relative)
      (missing : NoMatch query (filter Entry (accepted excluded source) source))
      (entry : Entry)
      (member : list_elem Entry entry (copy_selection excluded source))
    : IsTrue (path_eq query (entry_path entry)) → Bottom =
  let
    keep = copy_entry excluded source;
    eligible =
      writable_accepted
        excluded
        source
        entry
        ((proof left for bool_and)
          (writable excluded source entry)
          (is_file_entry entry)
          (selected_entry keep source entry member))
  in
    no_accepted_entry
      excluded
      source
      query
      missing
      entry
      (from_filter keep source entry member)
      eligible

theorem prune_absent_query
      (excluded : List Relative)
      (source : List Entry)
      (target : List Entry)
      (contents : Contents)
      (target_contents : Contents)
      (query : Relative)
      (distinct : IsTrue (distinct_paths target))
      (clean : IsTrue (target_clean target))
      (missing : NoMatch query (filter Entry (accepted excluded source) source))
      (unheld : Equal Bool (held_path excluded source query) False)
    : Equal
        (Option Node)
        (run_plan
          contents
          (prunes excluded source target)
          (view_of target_contents (filter Entry (target_listed target) target))
          query)
        (None Node) =
  let
    listed = filter Entry (target_listed target) target;
    initial = view_of target_contents listed;
    selection = prune_selection excluded source target;
    keep = prune_entry excluded source target;
    after_prunes = run_plan contents (prunes excluded source target) initial query;
    goal = Equal (Option Node) after_prunes (None Node)
  in
    with_view
      target_contents
      listed
      query
      goal
      (λno_target.
        λempty.
          trans
            (Option Node)
            after_prunes
            (initial query)
            (None Node)
            (run_phase_misses
              contents
              prune_action
              selection
              query
              initial
              prune_path
              (λentry.
                λmember.
                  λhit.
                    let
                      sorted_member =
                        (proof member for sort)
                          Entry
                          deeper_first
                          (filter Entry keep target)
                          entry
                          member;
                      original_member = from_filter keep target entry sorted_member;
                      selected = selected_entry keep target entry sorted_member;
                      is_listed =
                        (proof left for bool_and)
                          (target_listed target entry)
                          (prune_rest excluded source entry)
                          selected
                    in
                      no_target
                        entry
                        (list_elem_filter_complete
                          Entry
                          (target_listed target)
                          entry
                          target
                          original_member
                          is_listed)
                        hit))
            empty)
      (λentry.
        λmember.
          λhit.
            λobserved.
              let
                original_member = from_filter (target_listed target) target entry member;
                is_listed = selected_entry (target_listed target) target entry member;
                regular = listed_target_regular target entry clean original_member is_listed;
                selected =
                  into_sorted_filter
                    deeper_first
                    keep
                    target
                    entry
                    original_member
                    (prune_when_absent
                      excluded
                      source
                      target
                      query
                      entry
                      clean
                      original_member
                      is_listed
                      hit
                      missing
                      (unheld_path excluded source query (entry_path entry) unheld hit))
              in
                run_phase_exact
                  contents
                  prune_action
                  selection
                  target
                  query
                  initial
                  entry
                  (None Node)
                  prune_path
                  (from_sorted_filter deeper_first keep target)
                  distinct
                  hit
                  selected
                  (λbefore. prune_writes contents entry query before regular hit))

theorem query_absent_after_modes
      (excluded : List Relative)
      (source : List Entry)
      (target : List Entry)
      (contents : Contents)
      (target_contents : Contents)
      (query : Relative)
      (distinct : IsTrue (distinct_paths target))
      (clean : IsTrue (target_clean target))
      (missing : NoMatch query (filter Entry (accepted excluded source) source))
      (unheld : Equal Bool (held_path excluded source query) False)
    : Equal
        (Option Node)
        (after_modes excluded source target contents target_contents query)
        (None Node) =
  let
    initial = view_of target_contents (filter Entry (target_listed target) target);
    pruned = run_plan contents (prunes excluded source target) initial;
    made = run_plan contents (makes excluded source target) pruned;
    copied = run_plan contents (copies excluded source) made;
    moded = run_plan contents (directory_modes excluded source) copied
  in
    trans
      (Option Node)
      (moded query)
      (copied query)
      (None Node)
      (run_phase_misses
        contents
        directory_mode_action
        (mode_selection excluded source)
        query
        copied
        mode_path
        (mode_absent excluded source query missing))
      (trans
        (Option Node)
        (copied query)
        (made query)
        (None Node)
        (run_phase_misses
          contents
          copy_action
          (copy_selection excluded source)
          query
          made
          copy_path
          (copy_absent excluded source query missing))
        (trans
          (Option Node)
          (made query)
          (pruned query)
          (None Node)
          (run_phase_misses
            contents
            make_action
            (make_selection excluded source target)
            query
            pruned
            make_path
            (make_absent excluded source target query missing))
          (prune_absent_query
            excluded
            source
            target
            contents
            target_contents
            query
            distinct
            clean
            missing
            unheld)))

fn before_copies
      (excluded : List Relative)
      (source : List Entry)
      (target : List Entry)
      (contents : Contents)
      (target_contents : Contents)
    : State =
  let
    initial = view_of target_contents (filter Entry (target_listed target) target);
    pruned = run_plan contents (prunes excluded source target) initial
  in
    run_plan contents (makes excluded source target) pruned

fn after_modes
      (excluded : List Relative)
      (source : List Entry)
      (target : List Entry)
      (contents : Contents)
      (target_contents : Contents)
    : State =
  let copied =
    run_plan
      contents
      (copies excluded source)
      (before_copies excluded source target contents target_contents)
  in
    run_plan contents (directory_modes excluded source) copied

theorem file_cannot_be_directory
      (entry : Entry)
    : IsTrue (is_file_entry entry) → IsTrue (is_directory_entry entry) → Bottom =
  match entry {
    MkEntry path kind ↦
      match kind {
        EntryFile _ ↦ λfile. λdirectory. directory;
        EntryDirectory _ ↦ λfile. λdirectory. file;
        EntryOther ↦ λfile. λdirectory. file
      }
  }

theorem mode_misses_file
      (excluded : List Relative)
      (source : List Entry)
      (query : Relative)
      (writer : Entry)
      (distinct : IsTrue (distinct_paths source))
      (in_source : list_elem Entry writer source)
      (file : IsTrue (is_file_entry writer))
      (hit : IsTrue (path_eq query (entry_path writer)))
      (entry : Entry)
      (member : list_elem Entry entry (mode_selection excluded source))
    : IsTrue (path_eq query (entry_path entry)) → Bottom =
  λentry_hit.
    let
      keep = mode_entry excluded source;
      filtered = filter Entry keep source;
      selected = (proof member for sort) Entry deeper_first filtered entry member;
      original = from_filter keep source entry selected;
      directory =
        (proof right for bool_and)
          (writable excluded source entry)
          (is_directory_entry entry)
          (selected_entry keep source entry selected);
      same =
        query_entries_equal source query writer entry distinct in_source original hit entry_hit;
      also_file : IsTrue (is_file_entry entry) =
        J (λactual _. IsTrue (is_file_entry actual)) file same
    in
      file_cannot_be_directory entry also_file directory

theorem accepted_not_other
      (excluded : List Relative) (source : List Entry) (entry : Entry)
    : IsTrue (accepted excluded source entry) → IsTrue (bool_not (is_other_entry entry)) =
  (proof left for bool_and)
    (bool_not (is_other_entry entry))
    (bool_and
      (target_listed source entry)
      (bool_not (excluded_path excluded (entry_path entry))))

theorem if_regular
      (entry : Entry) (goal : Prop)
    : IsTrue (bool_not (is_other_entry entry))
      → (IsTrue (is_file_entry entry) → goal)
      → (IsTrue (is_directory_entry entry) → goal)
      → goal =
  match entry {
    MkEntry path kind ↦
      match kind {
        EntryFile _ ↦ λregular. λfile. λdirectory. file Proved;
        EntryDirectory _ ↦ λregular. λfile. λdirectory. directory Proved;
        EntryOther ↦ λregular. λfile. λdirectory. absurd regular
      }
  }

theorem query_present_after_modes
      (excluded : List Relative)
      (source : List Entry)
      (target : List Entry)
      (contents : Contents)
      (target_contents : Contents)
      (query : Relative)
      (entry : Entry)
      (distinct : IsTrue (distinct_paths source))
      (member : list_elem Entry entry (filter Entry (accepted excluded source) source))
      (hit : IsTrue (path_eq query (entry_path entry)))
      (outside : IsTrue (bool_not (held_path excluded source (entry_path entry))))
    : Equal
        (Option Node)
        (after_modes excluded source target contents target_contents query)
        (entry_node contents entry) =
  let
    eligible = accepted excluded source;
    in_source = from_filter eligible source entry member;
    is_accepted = selected_entry eligible source entry member;
    is_writable =
      (proof intro for bool_and)
        (eligible entry)
        (bool_not (held_path excluded source (entry_path entry)))
        is_accepted
        outside;
    made = before_copies excluded source target contents target_contents;
    copied = run_plan contents (copies excluded source) made;
    moded = after_modes excluded source target contents target_contents;
    node = entry_node contents entry;
    goal = Equal (Option Node) (moded query) node
  in
    if_regular
      entry
      goal
      (accepted_not_other excluded source entry is_accepted)
      (λfile.
        let
          keep = copy_entry excluded source;
          selected =
            list_elem_filter_complete
              Entry
              keep
              entry
              source
              in_source
              ((proof intro for bool_and)
                (writable excluded source entry)
                (is_file_entry entry)
                is_writable
                file)
        in
          trans
            (Option Node)
            (moded query)
            (copied query)
            node
            (run_phase_misses
              contents
              directory_mode_action
              (mode_selection excluded source)
              query
              copied
              mode_path
              (mode_misses_file excluded source query entry distinct in_source file hit))
            (run_phase_exact
              contents
              copy_action
              (copy_selection excluded source)
              source
              query
              made
              entry
              node
              copy_path
              (from_filter keep source)
              distinct
              hit
              selected
              (λbefore. copy_writes contents entry query before file hit)))
      (λdirectory.
        let
          keep = mode_entry excluded source;
          selected =
            into_sorted_filter
              deeper_first
              keep
              source
              entry
              in_source
              ((proof intro for bool_and)
                (writable excluded source entry)
                (is_directory_entry entry)
                is_writable
                directory)
        in
          run_phase_exact
            contents
            directory_mode_action
            (mode_selection excluded source)
            source
            query
            copied
            entry
            node
            mode_path
            (from_sorted_filter deeper_first keep source)
            distinct
            hit
            selected
            (λbefore. mode_writes contents entry query before directory hit))

theorem reproduce_unheld
      (excluded : List Relative)
      (source : List Entry)
      (target : List Entry)
      (contents : Contents)
      (target_contents : Contents)
      (source_distinct : IsTrue (distinct_paths source))
      (target_distinct : IsTrue (distinct_paths target))
      (clean : IsTrue (target_clean target))
      (query : Relative)
      (unheld : Equal Bool (held_path excluded source query) False)
    : Equal
        (Option Node)
        (run_plan
          contents
          (mirror_plan excluded source target)
          (view_of target_contents (filter Entry (target_listed target) target))
          query)
        (accepted_view contents excluded source query) =
  let
    initial = view_of target_contents (filter Entry (target_listed target) target);
    moded = after_modes excluded source target contents target_contents;
    planned = run_plan contents (mirror_plan excluded source target) initial query;
    completed = run_plan contents (refusals excluded source) moded query;
    expected = accepted_view contents excluded source query;
    goal = Equal (Option Node) (moded query) expected
  in
    trans
      (Option Node)
      planned
      completed
      expected
      (grouped_plan
        contents
        (prunes excluded source target)
        (makes excluded source target)
        (copies excluded source)
        (directory_modes excluded source)
        (refusals excluded source)
        initial
        query)
      (trans
        (Option Node)
        completed
        (moded query)
        expected
        (refuse_unchanged contents (refusal_entries excluded source) moded query)
        (with_view
          contents
          (filter Entry (accepted excluded source) source)
          query
          goal
          (λmissing.
            λempty.
              trans
                (Option Node)
                (moded query)
                (None Node)
                expected
                (query_absent_after_modes
                  excluded
                  source
                  target
                  contents
                  target_contents
                  query
                  target_distinct
                  clean
                  missing
                  unheld)
                (sym (Option Node) expected (None Node) empty))
          (λentry.
            λmember.
              λhit.
                λfound.
                  let node =
                    entry_node contents entry
                  in
                    trans
                      (Option Node)
                      (moded query)
                      node
                      expected
                      (query_present_after_modes
                        excluded
                        source
                        target
                        contents
                        target_contents
                        query
                        entry
                        source_distinct
                        member
                        hit
                        (unheld_path excluded source query (entry_path entry) unheld hit))
                      (sym (Option Node) expected node found))))

fn prune_rest (excluded : List Relative) (source : List Entry) (entry : Entry) : Bool =
  bool_and
    (bool_not (is_other_entry entry))
    (bool_and
      (bool_not (held_path excluded source (entry_path entry)))
      (bool_not (kept_by (accepted excluded source) source entry)))

theorem writable_accepted
      (excluded : List Relative) (source : List Entry) (entry : Entry)
    : IsTrue (writable excluded source entry) → IsTrue (accepted excluded source entry) =
  (proof left for bool_and)
    (accepted excluded source entry)
    (bool_not (held_path excluded source (entry_path entry)))

theorem writable_outside
      (excluded : List Relative) (source : List Entry) (entry : Entry)
    : IsTrue (writable excluded source entry)
      → IsTrue (bool_not (held_path excluded source (entry_path entry))) =
  (proof right for bool_and)
    (accepted excluded source entry)
    (bool_not (held_path excluded source (entry_path entry)))

theorem prune_outside_entry
      (excluded : List Relative) (source : List Entry) (target : List Entry) (entry : Entry)
    : IsTrue (prune_entry excluded source target entry)
      → IsTrue (bool_not (held_path excluded source (entry_path entry))) =
  λpruned.
    let
      regular = bool_not (is_other_entry entry);
      unheld = bool_not (held_path excluded source (entry_path entry));
      absent = bool_not (kept_by (accepted excluded source) source entry);
      rest =
        (proof right for bool_and)
          (target_listed target entry)
          (prune_rest excluded source entry)
          pruned
    in
      (proof left for bool_and)
        unheld
        absent
        ((proof right for bool_and) regular (bool_and unheld absent) rest)

theorem unheld_path
      (excluded : List Relative) (source : List Entry) (query : Relative) (path : Relative)
    : Equal Bool (held_path excluded source query) False
      → IsTrue (path_eq query path)
      → IsTrue (bool_not (held_path excluded source path)) =
  λunheld.
    λhit.
      J
        (λactual _. IsTrue (bool_not (held_path excluded source actual)))
        (J
          (λflag _. IsTrue (bool_not flag))
          Proved
          (sym Bool (held_path excluded source query) False unheld))
        (path_same query path hit)

theorem held_conflict
      (excluded : List Relative) (source : List Entry) (query : Relative) (path : Relative)
    : IsTrue (held_path excluded source query)
      → IsTrue (bool_not (held_path excluded source path))
      → IsTrue (path_eq query path)
      → Bottom =
  λheld.
    λoutside.
      λhit.
        not_true
          (held_path excluded source path)
          outside
          (J
            (λactual _. IsTrue (held_path excluded source actual))
            held
            (path_same query path hit))

theorem prune_outside
      (held : Relative → Bool) (entry : Entry)
    : IsTrue (bool_not (held (entry_path entry)))
      → IsTrue (action_outside held (prune_action entry)) =
  match entry {
    MkEntry path kind ↦
      match kind {
        EntryFile _ ↦ λoutside. outside;
        EntryDirectory _ ↦ λoutside. outside;
        EntryOther ↦ λoutside. Proved
      }
  }

theorem copy_outside
      (held : Relative → Bool) (entry : Entry)
    : IsTrue (bool_not (held (entry_path entry)))
      → IsTrue (action_outside held (copy_action entry)) =
  match entry {
    MkEntry path kind ↦
      match kind {
        EntryFile _ ↦ λoutside. outside;
        EntryDirectory _ ↦ λoutside. Proved;
        EntryOther ↦ λoutside. Proved
      }
  }

theorem mode_outside
      (held : Relative → Bool) (entry : Entry)
    : IsTrue (bool_not (held (entry_path entry)))
      → IsTrue (action_outside held (directory_mode_action entry)) =
  match entry {
    MkEntry path kind ↦
      match kind {
        EntryFile _ ↦ λoutside. Proved;
        EntryDirectory _ ↦ λoutside. outside;
        EntryOther ↦ λoutside. Proved
      }
  }

theorem prunes_outside
      (excluded : List Relative) (source : List Entry) (target : List Entry)
    : IsTrue
        (all_actions
          (action_outside (held_path excluded source))
          (prunes excluded source target)) =
  let
    held = held_path excluded source;
    keep = prune_entry excluded source target;
    selected = filter Entry keep target
  in
    all_mapped
      (action_outside held)
      prune_action
      (sort Entry deeper_first selected)
      (λentry.
        λmember.
          prune_outside
            held
            entry
            (prune_outside_entry
              excluded
              source
              target
              entry
              (selected_entry
                keep
                target
                entry
                ((proof member for sort) Entry deeper_first selected entry member))))

theorem makes_outside
      (excluded : List Relative) (source : List Entry) (target : List Entry)
    : IsTrue
        (all_actions
          (action_outside (held_path excluded source))
          (makes excluded source target)) =
  let
    keep = make_entry excluded source target;
    selected = filter Entry keep source
  in
    all_mapped
      (action_outside (held_path excluded source))
      make_action
      (sort Entry shallower_first selected)
      (λentry.
        λmember.
          let
            made =
              selected_entry
                keep
                source
                entry
                ((proof member for sort) Entry shallower_first selected entry member);
            directory =
              (proof left for bool_and)
                (mode_entry excluded source entry)
                (bool_not (kept_by (target_listed target) target entry))
                made
          in
            writable_outside
              excluded
              source
              entry
              ((proof left for bool_and)
                (writable excluded source entry)
                (is_directory_entry entry)
                directory))

theorem copies_outside
      (excluded : List Relative) (source : List Entry)
    : IsTrue
        (all_actions (action_outside (held_path excluded source)) (copies excluded source)) =
  let
    held = held_path excluded source;
    keep = copy_entry excluded source
  in
    all_mapped
      (action_outside held)
      copy_action
      (filter Entry keep source)
      (λentry.
        λmember.
          copy_outside
            held
            entry
            (writable_outside
              excluded
              source
              entry
              ((proof left for bool_and)
                (writable excluded source entry)
                (is_file_entry entry)
                (selected_entry keep source entry member))))

theorem directory_modes_outside
      (excluded : List Relative) (source : List Entry)
    : IsTrue
        (all_actions
          (action_outside (held_path excluded source))
          (directory_modes excluded source)) =
  let
    held = held_path excluded source;
    keep = mode_entry excluded source;
    selected = filter Entry keep source
  in
    all_mapped
      (action_outside held)
      directory_mode_action
      (sort Entry deeper_first selected)
      (λentry.
        λmember.
          mode_outside
            held
            entry
            (writable_outside
              excluded
              source
              entry
              ((proof left for bool_and)
                (writable excluded source entry)
                (is_directory_entry entry)
                (selected_entry
                  keep
                  source
                  entry
                  ((proof member for sort) Entry deeper_first selected entry member)))))

theorem mode_held
      (excluded : List Relative)
      (source : List Entry)
      (query : Relative)
      (held : IsTrue (held_path excluded source query))
      (entry : Entry)
      (member : list_elem Entry entry (mode_selection excluded source))
    : IsTrue (path_eq query (entry_path entry)) → Bottom =
  let
    keep = mode_entry excluded source;
    selected =
      (proof member for sort) Entry deeper_first (filter Entry keep source) entry member
  in
    held_conflict
      excluded
      source
      query
      (entry_path entry)
      held
      (writable_outside
        excluded
        source
        entry
        ((proof left for bool_and)
          (writable excluded source entry)
          (is_directory_entry entry)
          (selected_entry keep source entry selected)))

theorem copy_held
      (excluded : List Relative)
      (source : List Entry)
      (query : Relative)
      (held : IsTrue (held_path excluded source query))
      (entry : Entry)
      (member : list_elem Entry entry (copy_selection excluded source))
    : IsTrue (path_eq query (entry_path entry)) → Bottom =
  held_conflict
    excluded
    source
    query
    (entry_path entry)
    held
    (writable_outside
      excluded
      source
      entry
      ((proof left for bool_and)
        (writable excluded source entry)
        (is_file_entry entry)
        (selected_entry (copy_entry excluded source) source entry member)))

theorem make_held
      (excluded : List Relative)
      (source : List Entry)
      (target : List Entry)
      (query : Relative)
      (held : IsTrue (held_path excluded source query))
      (entry : Entry)
      (member : list_elem Entry entry (make_selection excluded source target))
    : IsTrue (path_eq query (entry_path entry)) → Bottom =
  let
    keep = make_entry excluded source target;
    selected =
      (proof member for sort) Entry shallower_first (filter Entry keep source) entry member;
    directory =
      (proof left for bool_and)
        (mode_entry excluded source entry)
        (bool_not (kept_by (target_listed target) target entry))
        (selected_entry keep source entry selected)
  in
    held_conflict
      excluded
      source
      query
      (entry_path entry)
      held
      (writable_outside
        excluded
        source
        entry
        ((proof left for bool_and)
          (writable excluded source entry)
          (is_directory_entry entry)
          directory))

theorem prune_held
      (excluded : List Relative)
      (source : List Entry)
      (target : List Entry)
      (query : Relative)
      (held : IsTrue (held_path excluded source query))
      (entry : Entry)
      (member : list_elem Entry entry (prune_selection excluded source target))
    : IsTrue (path_eq query (entry_path entry)) → Bottom =
  let
    keep = prune_entry excluded source target;
    selected =
      (proof member for sort) Entry deeper_first (filter Entry keep target) entry member
  in
    held_conflict
      excluded
      source
      query
      (entry_path entry)
      held
      (prune_outside_entry
        excluded
        source
        target
        entry
        (selected_entry keep target entry selected))

theorem held_unchanged
      (excluded : List Relative)
      (source : List Entry)
      (target : List Entry)
      (contents : Contents)
      (target_contents : Contents)
      (query : Relative)
      (held : IsTrue (held_path excluded source query))
    : Equal
        (Option Node)
        (run_plan
          contents
          (mirror_plan excluded source target)
          (view_of target_contents (filter Entry (target_listed target) target))
          query)
        (view_of target_contents (filter Entry (target_listed target) target) query) =
  let
    initial = view_of target_contents (filter Entry (target_listed target) target);
    pruned = run_plan contents (prunes excluded source target) initial;
    made = run_plan contents (makes excluded source target) pruned;
    copied = run_plan contents (copies excluded source) made;
    moded = run_plan contents (directory_modes excluded source) copied;
    planned = run_plan contents (mirror_plan excluded source target) initial query;
    completed = run_plan contents (refusals excluded source) moded query;
    unchanged = initial query
  in
    trans
      (Option Node)
      planned
      completed
      unchanged
      (grouped_plan
        contents
        (prunes excluded source target)
        (makes excluded source target)
        (copies excluded source)
        (directory_modes excluded source)
        (refusals excluded source)
        initial
        query)
      (trans
        (Option Node)
        completed
        (moded query)
        unchanged
        (refuse_unchanged contents (refusal_entries excluded source) moded query)
        (trans
          (Option Node)
          (moded query)
          (copied query)
          unchanged
          (run_phase_misses
            contents
            directory_mode_action
            (mode_selection excluded source)
            query
            copied
            mode_path
            (mode_held excluded source query held))
          (trans
            (Option Node)
            (copied query)
            (made query)
            unchanged
            (run_phase_misses
              contents
              copy_action
              (copy_selection excluded source)
              query
              made
              copy_path
              (copy_held excluded source query held))
            (trans
              (Option Node)
              (made query)
              (pruned query)
              unchanged
              (run_phase_misses
                contents
                make_action
                (make_selection excluded source target)
                query
                pruned
                make_path
                (make_held excluded source target query held))
              (run_phase_misses
                contents
                prune_action
                (prune_selection excluded source target)
                query
                initial
                prune_path
                (prune_held excluded source target query held))))))

theorem mirrored_held
      (contents : Contents)
      (target_contents : Contents)
      (excluded : List Relative)
      (source : List Entry)
      (target : List Entry)
      (query : Relative)
    : IsTrue (held_path excluded source query)
      → Equal
        (Option Node)
        (mirrored_view contents target_contents excluded source target query)
        (view_of target_contents (filter Entry (target_listed target) target) query) =
  cong
    Bool
    (Option Node)
    (held_path excluded source query)
    True
    (λflag.
      match flag {
        True ↦ view_of target_contents (filter Entry (target_listed target) target) query;
        False ↦ accepted_view contents excluded source query
      })

theorem mirrored_unheld
      (contents : Contents)
      (target_contents : Contents)
      (excluded : List Relative)
      (source : List Entry)
      (target : List Entry)
      (query : Relative)
    : Equal Bool (held_path excluded source query) False
      → Equal
        (Option Node)
        (mirrored_view contents target_contents excluded source target query)
        (accepted_view contents excluded source query) =
  cong
    Bool
    (Option Node)
    (held_path excluded source query)
    False
    (λflag.
      match flag {
        True ↦ view_of target_contents (filter Entry (target_listed target) target) query;
        False ↦ accepted_view contents excluded source query
      })

theorem reproduce_query
      (excluded : List Relative)
      (source : List Entry)
      (target : List Entry)
      (contents : Contents)
      (target_contents : Contents)
      (source_distinct : IsTrue (distinct_paths source))
      (target_distinct : IsTrue (distinct_paths target))
      (clean : IsTrue (target_clean target))
      (query : Relative)
    : Equal
        (Option Node)
        (run_plan
          contents
          (mirror_plan excluded source target)
          (view_of target_contents (filter Entry (target_listed target) target))
          query)
        (mirrored_view contents target_contents excluded source target query) =
  reproduce_flag
    excluded
    source
    target
    contents
    target_contents
    source_distinct
    target_distinct
    clean
    query
    (held_path excluded source query)
    Refl

theorem reproduce_flag
      (excluded : List Relative)
      (source : List Entry)
      (target : List Entry)
      (contents : Contents)
      (target_contents : Contents)
      (source_distinct : IsTrue (distinct_paths source))
      (target_distinct : IsTrue (distinct_paths target))
      (clean : IsTrue (target_clean target))
      (query : Relative)
      (flag : Bool)
    : Equal Bool (held_path excluded source query) flag
      → Equal
        (Option Node)
        (run_plan
          contents
          (mirror_plan excluded source target)
          (view_of target_contents (filter Entry (target_listed target) target))
          query)
        (mirrored_view contents target_contents excluded source target query) =
  let
    initial = view_of target_contents (filter Entry (target_listed target) target);
    planned = run_plan contents (mirror_plan excluded source target) initial query;
    mirrored = mirrored_view contents target_contents excluded source target query;
    accepted_query = accepted_view contents excluded source query
  in
    match flag {
      True ↦
        λheld.
          trans
            (Option Node)
            planned
            (initial query)
            mirrored
            (held_unchanged excluded source target contents target_contents query held)
            (sym
              (Option Node)
              mirrored
              (initial query)
              (mirrored_held contents target_contents excluded source target query held));
      False ↦
        λunheld.
          trans
            (Option Node)
            planned
            accepted_query
            mirrored
            (reproduce_unheld
              excluded
              source
              target
              contents
              target_contents
              source_distinct
              target_distinct
              clean
              query
              unheld)
            (sym
              (Option Node)
              mirrored
              accepted_query
              (mirrored_unheld contents target_contents excluded source target query unheld))
    }
```

## Using it

List entries relative to the root being walked. Include parent directories in
the listing. Supply exclusion prefixes as lists of raw path segments; an
exclusion removes both its own entry and its descendants from the source view.

## Laws & proofs

`MirrorPathsConfined` states that a non-refusal action has a confined path
and listed directory prefixes. A path is held (`held_path`) when it is not
excluded and a listed source entry of another kind, such as a symlink, FIFO
or socket, sits at it or above it. `MirrorReproducesSource` states pointwise
agreement in the model with `mirrored_view`, given distinct paths in both
listings and a clean target: a held path keeps its initial target view, and
any other path takes the accepted source view. `MirrorRefusalsHandsOff`
states, with no hypotheses, that no prune, directory, copy or mode action in
the plan has a held path. The model treats bytes as functions of relative
file paths.

## Design notes

Index directory paths by segment before testing entries. A node is marked
only when its exact path occurs as a directory in the listing, so an
unlisted parent stays unlisted even if a descendant appears. Checking a
proper prefix follows one edge and checks that mark. A filter shares its
index across entries instead of rescanning the listing at each ancestor.

Prune children before parents and create parents before children. Apply
source directory modes after the file copies, deepest first, so a parent
mode change does not interfere with its descendants. Refusals leave the
model unchanged. A refused entry also holds the destination at and beneath
its path, except where an exclusion applies. The model does not prove that
effects succeed: the caller must stop on a failure, and the host must enforce
its own resolution policy.

## References

- [POSIX paths](Path/Posix.ken.md) defines segment validity.
- [Host capabilities](../../../../spec/30-surface/38-ffi-io.md) describes
  scoped filesystem effects.

## Trust & derivation

The pure definitions use byte-list equality, path validity, and list
operations. No filesystem capability participates in the state model.
