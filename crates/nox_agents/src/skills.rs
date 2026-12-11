//! Claude Code skills and subagents on disk (SPEC §7.14): where they live, and the name /
//! description in their front matter. Read-only; nox only lists and previews them.
//!
//! A skill is a directory holding a `SKILL.md`, a subagent is a Markdown file. Personal
//! ("global") ones are under `~/.claude/skills` and `~/.claude/agents` (or the same directories
//! of `$CLAUDE_CONFIG_DIR`), project ones under `.claude/skills` and `.claude/agents` of the
//! working directory and of every directory above it up to the repository root.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

/// The file that makes a directory a skill.
pub const SKILL_FILE: &str = "SKILL.md";

/// How deep below its `skills` / `agents` directory a definition may sit:
/// `skills/<name>/SKILL.md` is the usual place, synced skills are grouped one or two
/// directories deeper; subagents may be grouped in subdirectories.
const MAX_DEPTH: usize = 3;

/// What a definition file defines.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// `skills/<name>/SKILL.md`.
    Skill,
    /// `agents/<name>.md`.
    Subagent,
}

impl Kind {
    /// The directory below `.claude` that holds this kind.
    #[must_use]
    pub fn dir_name(self) -> &'static str {
        match self {
            Kind::Skill => "skills",
            Kind::Subagent => "agents",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    /// From a `.claude` directory of the project.
    Project,
    /// From the user's `~/.claude`.
    Global,
}

/// One skill or subagent found on disk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Definition {
    /// The front matter's `name`, else the skill's directory name / the subagent's file stem.
    pub name: String,
    /// The front matter's `description`, on one line; empty when there is none.
    pub description: String,
    pub scope: Scope,
    /// The `SKILL.md` / subagent file.
    pub path: PathBuf,
}

/// The user's directory of `kind`: `$CLAUDE_CONFIG_DIR/skills`, else `~/.claude/skills`
/// (`agents` for subagents).
#[must_use]
pub fn global_dir(kind: Kind) -> PathBuf {
    let config = std::env::var_os("CLAUDE_CONFIG_DIR").filter(|v| !v.is_empty()).map_or_else(
        || dirs::home_dir().unwrap_or_else(|| PathBuf::from("/")).join(".claude"),
        PathBuf::from,
    );
    config.join(kind.dir_name())
}

/// The `.claude/skills` (or `.claude/agents`) directories that apply in `cwd`, nearest first:
/// the one in `cwd` and in each directory above it up to the repository root (the first one
/// holding `.git`). Outside a repository only `cwd` itself counts. `global` is never listed, so
/// `~` doesn't show the user's own definitions as a project's.
#[must_use]
pub fn project_dirs(kind: Kind, cwd: &Path, global: &Path) -> Vec<PathBuf> {
    let top = cwd.ancestors().find(|a| a.join(".git").exists()).unwrap_or(cwd);
    let mut dirs = Vec::new();
    for a in cwd.ancestors() {
        let d = a.join(".claude").join(kind.dir_name());
        if d != global && d.is_dir() {
            dirs.push(d);
        }
        if a == top {
            break;
        }
    }
    dirs
}

/// Every definition of `kind` that applies in `cwd`: the project's first (sorted by name; with
/// the same name in two project directories the nearer one wins), then the ones in `global`.
#[must_use]
pub fn discover(kind: Kind, cwd: Option<&Path>, global: &Path) -> Vec<Definition> {
    let mut project = Vec::new();
    let mut seen = HashSet::new();
    for dir in cwd.map(|c| project_dirs(kind, c, global)).unwrap_or_default() {
        let mut found = Vec::new();
        scan(kind, &dir, Scope::Project, MAX_DEPTH, &mut found);
        // Names taken by a nearer directory hide this one's; within one directory all show.
        found.retain(|s| !seen.contains(&s.name));
        seen.extend(found.iter().map(|s| s.name.clone()));
        project.extend(found);
    }
    let mut global_defs = Vec::new();
    scan(kind, global, Scope::Global, MAX_DEPTH, &mut global_defs);
    for list in [&mut project, &mut global_defs] {
        list.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()).then(a.path.cmp(&b.path)));
    }
    project.extend(global_defs);
    project
}

fn scan(kind: Kind, dir: &Path, scope: Scope, depth: usize, out: &mut Vec<Definition>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        // `is_dir` / `is_file` follow symlinks: definitions are often linked in from elsewhere.
        let (file, fallback) = if path.is_dir() {
            let skill = path.join(SKILL_FILE);
            if kind == Kind::Skill && skill.is_file() {
                (skill, entry.file_name().to_string_lossy().into_owned())
            } else {
                if depth > 1 {
                    scan(kind, &path, scope, depth - 1, out);
                }
                continue;
            }
        } else if kind == Kind::Subagent
            && path.extension().is_some_and(|e| e.eq_ignore_ascii_case("md"))
            && path.is_file()
        {
            let stem = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
            (path, stem)
        } else {
            continue;
        };
        let text = std::fs::read_to_string(&file).unwrap_or_default();
        let meta = parse(&text);
        out.push(Definition {
            name: meta.name.filter(|n| !n.is_empty()).unwrap_or(fallback),
            description: meta.description.unwrap_or_default(),
            scope,
            path: file,
        });
    }
}

/// A `SKILL.md` or subagent file split into its front matter fields and the Markdown below it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SkillDoc<'a> {
    pub name: Option<String>,
    pub description: Option<String>,
    /// The text after the front matter (the whole text when there is none).
    pub body: &'a str,
}

/// Parse a `SKILL.md` or a subagent file. The front matter is YAML, but only the two top-level scalars nox shows
/// are read: plain, quoted, multi-line and block (`>` / `|`) values. Anything else is skipped.
#[must_use]
pub fn parse(text: &str) -> SkillDoc<'_> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let Some((front, body)) = split_front_matter(text) else {
        return SkillDoc { body: text, ..SkillDoc::default() };
    };
    let mut doc = SkillDoc { body: body.trim_start_matches(['\n', '\r']), ..SkillDoc::default() };
    let lines: Vec<&str> = front.lines().collect();
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i];
        i += 1;
        if line.starts_with([' ', '\t', '#']) {
            continue;
        }
        let Some((key, value)) = line.split_once(':') else { continue };
        // The value's continuation: the indented (or blank) lines that follow.
        let start = i;
        while i < lines.len() && (lines[i].trim().is_empty() || lines[i].starts_with([' ', '\t'])) {
            i += 1;
        }
        let value = scalar(value.trim(), &lines[start..i]);
        match key.trim() {
            "name" => doc.name = Some(value),
            "description" => doc.description = Some(value),
            _ => {}
        }
    }
    doc
}

/// `(front matter, rest)` when the text opens with a `---` line and has a closing one.
fn split_front_matter(text: &str) -> Option<(&str, &str)> {
    let rest = text.strip_prefix("---")?;
    let rest = rest.strip_prefix("\r\n").or_else(|| rest.strip_prefix('\n'))?;
    let mut pos = 0;
    for line in rest.split_inclusive('\n') {
        if line.trim_end() == "---" {
            return Some((&rest[..pos], &rest[pos + line.len()..]));
        }
        pos += line.len();
    }
    None
}

/// One YAML scalar as a single line of text.
fn scalar(first: &str, more: &[&str]) -> String {
    let more = more.iter().map(|l| l.trim()).filter(|l| !l.is_empty());
    // Block scalars (`>`, `|`, with chomping / indentation indicators): the text is below.
    if first.starts_with(['>', '|']) && first[1..].chars().all(|c| matches!(c, '+' | '-' | '0'..='9')) {
        return more.collect::<Vec<_>>().join(" ");
    }
    let joined = std::iter::once(first).filter(|l| !l.is_empty()).chain(more).collect::<Vec<_>>().join(" ");
    unquote(&joined)
}

fn unquote(s: &str) -> String {
    if s.len() >= 2 && s.starts_with('"') && s.ends_with('"') {
        let inner = &s[1..s.len() - 1];
        let mut out = String::with_capacity(inner.len());
        let mut chars = inner.chars();
        while let Some(c) = chars.next() {
            if c != '\\' {
                out.push(c);
                continue;
            }
            match chars.next() {
                Some('n') => out.push(' '),
                Some('t') => out.push('\t'),
                Some(other) => out.push(other),
                None => {}
            }
        }
        out
    } else if s.len() >= 2 && s.starts_with('\'') && s.ends_with('\'') {
        s[1..s.len() - 1].replace("''", "'")
    } else {
        // A plain scalar ends at a ` #` comment.
        s.split(" #").next().unwrap_or(s).trim_end().to_string()
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    fn write_skill(skills_dir: &Path, dir: &str, content: &str) -> PathBuf {
        let d = skills_dir.join(dir);
        fs::create_dir_all(&d).unwrap();
        let f = d.join(SKILL_FILE);
        fs::write(&f, content).unwrap();
        f
    }

    fn names(skills: &[Definition]) -> Vec<(&str, Scope)> {
        skills.iter().map(|s| (s.name.as_str(), s.scope)).collect()
    }

    #[test]
    fn parses_plain_front_matter_and_body() {
        let doc = parse(
            "---\nname: commit\ndescription: Create commits: nicely. # note\n---\n\n# Commit\n\nBody.\n",
        );
        assert_eq!(doc.name.as_deref(), Some("commit"));
        assert_eq!(doc.description.as_deref(), Some("Create commits: nicely."));
        assert_eq!(doc.body, "# Commit\n\nBody.\n");
    }

    #[test]
    fn parses_quoted_block_and_multiline_values() {
        let doc = parse(concat!(
            "---\r\n",
            "name: \"my \\\"skill\\\"\"\r\n",
            "description: >-\r\n",
            "  Folded text\r\n",
            "  over two lines.\r\n",
            "\r\n",
            "allowed-tools: Bash(git:*)\r\n",
            "metadata:\r\n",
            "  name: nested, ignored\r\n",
            "---\r\n",
            "Body",
        ));
        assert_eq!(doc.name.as_deref(), Some("my \"skill\""));
        assert_eq!(doc.description.as_deref(), Some("Folded text over two lines."));
        assert_eq!(doc.body, "Body");

        let doc = parse("---\nname: 'it''s'\ndescription: first\n  second\n# comment\n---\n");
        assert_eq!(doc.name.as_deref(), Some("it's"));
        assert_eq!(doc.description.as_deref(), Some("first second"));
        assert_eq!(doc.body, "");

        let doc = parse("---\ndescription: |\n  line one\n  line two\n---\nx");
        assert_eq!(doc.description.as_deref(), Some("line one line two"));
    }

    #[test]
    fn text_without_front_matter_is_all_body() {
        for text in ["# Just markdown\n", "---\nname: unterminated\n", "--- not a fence\n", ""] {
            let doc = parse(text);
            assert_eq!((doc.name, doc.description, doc.body), (None, None, text));
        }
        // A byte order mark doesn't hide the front matter.
        assert_eq!(parse("\u{feff}---\nname: bom\n---\n").name.as_deref(), Some("bom"));
    }

    #[test]
    fn discovers_project_skills_up_to_the_repo_root_and_global_ones() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().canonicalize().unwrap();
        let global = root.join("home/.claude/skills");
        let repo = root.join("home/code/repo");
        let sub = repo.join("crates/app");
        fs::create_dir_all(&sub).unwrap();
        fs::create_dir_all(repo.join(".git")).unwrap();

        write_skill(&global, "weight", "---\nname: weight\ndescription: Log weight.\n---\n");
        write_skill(&global, "synced/bucket/pdf", "---\nname: pdf\n---\n");
        write_skill(&global, "a/b/c/too-deep", "---\nname: too-deep\n---\n");
        fs::create_dir_all(global.join("empty-dir")).unwrap();
        fs::write(global.join("README.md"), "not a skill").unwrap();
        // Above the repository root: not part of the project.
        write_skill(&root.join("home/code/.claude/skills"), "outside", "---\nname: outside\n---\n");
        let far = write_skill(&repo.join(".claude/skills"), "deploy", "---\nname: deploy\n---\nfar");
        write_skill(&repo.join(".claude/skills"), "Audit", "no front matter");
        let near = write_skill(&sub.join(".claude/skills"), "deploy", "---\nname: deploy\n---\nnear");

        assert_eq!(
            project_dirs(Kind::Skill, &sub, &global),
            [sub.join(".claude/skills"), repo.join(".claude/skills")]
        );
        let skills = discover(Kind::Skill, Some(&sub), &global);
        assert_eq!(
            names(&skills),
            [
                ("Audit", Scope::Project),
                ("deploy", Scope::Project),
                ("pdf", Scope::Global),
                ("weight", Scope::Global),
            ]
        );
        assert_eq!(skills[1].path, near, "the nearer directory wins");
        assert_eq!(skills[0].description, "");
        assert_eq!(skills[3].description, "Log weight.");

        let skills = discover(Kind::Skill, Some(&repo), &global);
        assert_eq!(skills[1].path, far);

        // No working directory: only the global ones.
        assert_eq!(names(&discover(Kind::Skill, None, &global)).len(), 2);
    }

    #[test]
    fn outside_a_repository_only_the_directory_itself_counts() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().canonicalize().unwrap();
        let home = root.join("home");
        let global = home.join(".claude/skills");
        let dir = home.join("notes/deep");
        fs::create_dir_all(&dir).unwrap();
        write_skill(&global, "mine", "---\nname: mine\n---\n");
        write_skill(&home.join("notes/.claude/skills"), "parent", "---\nname: parent\n---\n");
        write_skill(&dir.join(".claude/skills"), "here", "---\nname: here\n---\n");

        assert_eq!(
            names(&discover(Kind::Skill, Some(&dir), &global)),
            [("here", Scope::Project), ("mine", Scope::Global)]
        );
        // In the home directory the user's own skills are global, not the project's.
        assert_eq!(names(&discover(Kind::Skill, Some(&home), &global)), [("mine", Scope::Global)]);
        // A missing directory is simply empty.
        assert!(discover(Kind::Skill, Some(&root.join("nope")), &root.join("nope/skills")).is_empty());
    }

    #[test]
    fn subagents_are_markdown_files() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().canonicalize().unwrap();
        let global = root.join("home/.claude/agents");
        let repo = root.join("repo");
        let agents = repo.join(".claude/agents");
        fs::create_dir_all(repo.join(".git")).unwrap();
        fs::create_dir_all(agents.join("review")).unwrap();
        fs::create_dir_all(&global).unwrap();
        fs::write(agents.join("tester.md"), "---\nname: test-runner\ndescription: Runs tests.\n---\nPrompt")
            .unwrap();
        fs::write(agents.join("review/security.MD"), "no front matter").unwrap();
        fs::write(agents.join("notes.txt"), "not an agent").unwrap();
        fs::write(global.join("explorer.md"), "---\nname: explorer\n---\n").unwrap();
        // A skill next to them is not a subagent.
        write_skill(&repo.join(".claude/skills"), "deploy", "---\nname: deploy\n---\n");

        assert_eq!(global_dir(Kind::Subagent).file_name().unwrap(), "agents");
        assert_eq!(global_dir(Kind::Skill).file_name().unwrap(), "skills");
        let found = discover(Kind::Subagent, Some(&repo), &global);
        assert_eq!(
            names(&found),
            [("security", Scope::Project), ("test-runner", Scope::Project), ("explorer", Scope::Global),]
        );
        assert_eq!(found[1].description, "Runs tests.");
        assert_eq!(found[1].path, agents.join("tester.md"));
        assert_eq!(names(&discover(Kind::Skill, Some(&repo), &global)), [("deploy", Scope::Project)]);
    }
}
