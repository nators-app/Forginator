use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

pub const MAX_TITLE: usize = 200;
pub const MAX_NOTE: usize = 1000;
pub const MAX_ITEMS: usize = 500;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ItemKind {
    Task,
    Review,
    Pending,
}

impl ItemKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            ItemKind::Task => "task",
            ItemKind::Review => "review",
            ItemKind::Pending => "pending",
        }
    }

    pub fn from_str_opt(s: &str) -> Option<Self> {
        match s {
            "task" => Some(ItemKind::Task),
            "review" => Some(ItemKind::Review),
            "pending" => Some(ItemKind::Pending),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParsedItem {
    pub code: Option<String>,
    pub title: String,
    pub kind: ItemKind,
    pub is_done: bool,
    pub note: Option<String>,
    pub section: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkippedLine {
    pub line: usize,
    pub reason: String,
    pub preview: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TokenBand {
    Under4k,
    Optimal4kTo10k,
    Over10k,
}

impl TokenBand {
    pub fn label(&self) -> &'static str {
        match self {
            TokenBand::Under4k => "초안 확장 구간 (4,000토큰 미만)",
            TokenBand::Optimal4kTo10k => "권장 심층 기획 구간 (4,000 ~ 10,000토큰)",
            TokenBand::Over10k => "분할 권장 구간 (10,000토큰 초과 · MCP 청크 읽기 활성)",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParsedPrd {
    pub title: String,
    pub items: Vec<ParsedItem>,
    pub review_count: usize,
    pub pending_count: usize,
    pub done_count: usize,
    pub note_count: usize,
    pub estimated_tokens: usize,
    pub token_band: TokenBand,
    pub sections: Vec<String>,
    pub skipped: Vec<SkippedLine>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConceptChunk {
    pub index: usize,
    pub total: usize,
    pub heading: String,
    pub tokens: usize,
    pub content: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DocForScan {
    pub title: String,
    pub source_md: String,
    pub items: Vec<ParsedItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CrossMismatch {
    pub code: String,
    pub docs: String,
    pub severity: String,
    pub detail: String,
}

/// 한국어 음절(평균 0.85~1.1토큰) + 영문/기호 단어 기준 토큰 추정기
pub fn estimate_tokens(text: &str) -> usize {
    let mut hangul_or_cjk = 0usize;
    let mut ascii_chars = 0usize;
    let mut punct = 0usize;
    for ch in text.chars() {
        let u = ch as u32;
        if (0xAC00..=0xD7A3).contains(&u)
            || (0x3130..=0x318F).contains(&u)
            || (0x4E00..=0x9FFF).contains(&u)
        {
            hangul_or_cjk += 1;
        } else if ch.is_ascii_alphanumeric() {
            ascii_chars += 1;
        } else if !ch.is_whitespace() {
            punct += 1;
        }
    }
    hangul_or_cjk + (ascii_chars + 3) / 4 + (punct + 1) / 2
}

pub fn classify_token_band(tokens: usize) -> TokenBand {
    if tokens < 4_000 {
        TokenBand::Under4k
    } else if tokens <= 10_000 {
        TokenBand::Optimal4kTo10k
    } else {
        TokenBand::Over10k
    }
}

pub fn item_key(code: Option<&str>, title: &str) -> String {
    if let Some(c) = code {
        let trimmed = c.trim();
        if !trimmed.is_empty() {
            return format!("code:{}", trimmed.to_uppercase());
        }
    }
    format!("title:{}", title.trim())
}

fn is_pending_section(section: &str) -> bool {
    const KEYWORDS: [&str; 7] = [
        "미결",
        "검토 필요",
        "정할 것",
        "결정할 것",
        "결정 필요",
        "확인하지 못한",
        "미결 질문",
    ];
    KEYWORDS.iter().any(|k| section.contains(k))
}

fn extract_leading_code(s: &str) -> (Option<String>, String) {
    let trimmed = s.trim();
    if let Some((first, rest)) = trimmed.split_once(char::is_whitespace) {
        let clean = first.trim_matches(|c: char| c == '*' || c == '`');
        if is_item_code(clean) {
            return (Some(clean.to_uppercase()), rest.trim().to_string());
        }
    }
    (None, trimmed.to_string())
}

pub fn is_item_code(s: &str) -> bool {
    let bytes = s.as_bytes();
    let Some(dash_pos) = bytes.iter().position(|&b| b == b'-') else {
        return false;
    };
    if !(1..=4).contains(&dash_pos) {
        return false;
    }
    let prefix = &bytes[..dash_pos];
    let suffix = &bytes[dash_pos + 1..];
    !suffix.is_empty()
        && suffix.len() <= 4
        && prefix.iter().all(|b| b.is_ascii_alphabetic())
        && suffix.iter().all(|b| b.is_ascii_digit())
}

fn split_table_cells(line: &str) -> Vec<String> {
    let t = line.trim();
    let inner = t.strip_prefix('|').unwrap_or(t);
    let inner = inner.strip_suffix('|').unwrap_or(inner);
    inner.split('|').map(|c| c.trim().to_string()).collect()
}

fn is_table_divider(cells: &[String]) -> bool {
    !cells.is_empty()
        && cells.iter().all(|c| {
            let clean = c.trim_matches(':');
            !clean.is_empty() && clean.chars().all(|ch| ch == '-')
        })
}

fn truncate_chars(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        s.to_string()
    } else {
        s.chars().take(max_chars).collect()
    }
}

pub fn parse_prd(text: &str, fallback_title: &str) -> ParsedPrd {
    let estimated_tokens = estimate_tokens(text);
    let token_band = classify_token_band(estimated_tokens);

    let mut title = String::new();
    let mut current_section = String::from("확인할 것");
    let mut sections: Vec<String> = Vec::new();
    let mut items: Vec<ParsedItem> = Vec::new();
    let mut seen_keys: HashSet<String> = HashSet::new();
    let mut skipped: Vec<SkippedLine> = Vec::new();

    let mut in_code_fence = false;
    let mut in_ox_comment = false;
    let mut table_headers: Option<Vec<String>> = None;
    let mut table_saw_divider = false;

    for (idx, raw_line) in text.lines().enumerate() {
        let line_no = idx + 1;
        if raw_line.chars().count() > 2000 {
            skipped.push(SkippedLine {
                line: line_no,
                reason: "2000자 초과 줄".to_string(),
                preview: truncate_chars(raw_line.trim(), 48),
            });
            continue;
        }
        let trimmed = raw_line.trim();

        if trimmed.starts_with("<!-- OX_PROPOSALS_JSON") {
            in_ox_comment = true;
        }
        if in_ox_comment {
            if trimmed.contains("-->") {
                in_ox_comment = false;
            }
            continue;
        }

        if trimmed.starts_with("```") {
            in_code_fence = !in_code_fence;
            table_headers = None;
            table_saw_divider = false;
            continue;
        }
        if in_code_fence {
            continue;
        }

        // Heading H1 -> Document Title
        if let Some(h1) = trimmed.strip_prefix("# ") {
            let h1_clean = h1.trim();
            if title.is_empty() && !h1_clean.is_empty() {
                title = truncate_chars(h1_clean, 100);
            }
            table_headers = None;
            table_saw_divider = false;
            continue;
        }

        // Heading H2 / H3 -> Section
        if let Some(h2) = trimmed
            .strip_prefix("## ")
            .or_else(|| trimmed.strip_prefix("### "))
        {
            let sec = truncate_chars(h2.trim(), 100);
            if !sec.is_empty() {
                if !sections.contains(&sec) {
                    sections.push(sec.clone());
                }
                current_section = sec;
            }
            table_headers = None;
            table_saw_divider = false;
            continue;
        }

        // Note line attached to preceding item (`> 주석`)
        if let Some(quote) = trimmed.strip_prefix('>') {
            let q = quote.trim();
            if !q.is_empty() && !items.is_empty() && table_headers.is_none() {
                if let Some(last) = items.last_mut() {
                    let merged = match &last.note {
                        Some(existing) => format!("{}\n{}", existing, q),
                        None => q.to_string(),
                    };
                    last.note = Some(truncate_chars(&merged, MAX_NOTE));
                }
                continue;
            }
        }

        // Markdown Table Parsing
        if trimmed.starts_with('|') && trimmed.matches('|').count() >= 2 {
            let cells = split_table_cells(trimmed);
            if table_headers.is_none() {
                table_headers = Some(cells);
                table_saw_divider = false;
                continue;
            }
            if !table_saw_divider && is_table_divider(&cells) {
                table_saw_divider = true;
                continue;
            }
            if table_saw_divider {
                if let Some(headers) = &table_headers {
                    maybe_push_table_item(
                        headers,
                        &cells,
                        &current_section,
                        line_no,
                        &mut items,
                        &mut seen_keys,
                        &mut skipped,
                    );
                }
                continue;
            }
        } else {
            table_headers = None;
            table_saw_divider = false;
        }

        // Checkbox item `- [ ] ...` or `- [x] ...`
        let checkbox = trimmed
            .strip_prefix("- [ ] ")
            .map(|r| (false, r))
            .or_else(|| trimmed.strip_prefix("- [x] ").map(|r| (true, r)))
            .or_else(|| trimmed.strip_prefix("- [X] ").map(|r| (true, r)))
            .or_else(|| trimmed.strip_prefix("* [ ] ").map(|r| (false, r)))
            .or_else(|| trimmed.strip_prefix("* [x] ").map(|r| (true, r)));

        if let Some((is_done, rest)) = checkbox {
            push_parsed_line(
                rest,
                is_done,
                &current_section,
                None,
                line_no,
                &mut items,
                &mut seen_keys,
                &mut skipped,
            );
            continue;
        }

        // Plain bullet or numbered list inside a pending section
        if is_pending_section(&current_section) {
            if let Some(rest) = trimmed
                .strip_prefix("- ")
                .or_else(|| trimmed.strip_prefix("* "))
            {
                push_parsed_line(
                    rest,
                    false,
                    &current_section,
                    Some(ItemKind::Pending),
                    line_no,
                    &mut items,
                    &mut seen_keys,
                    &mut skipped,
                );
                continue;
            }
            if let Some((num_part, rest)) = trimmed.split_once(". ") {
                if !num_part.is_empty() && num_part.chars().all(|c| c.is_ascii_digit()) {
                    push_parsed_line(
                        rest,
                        false,
                        &current_section,
                        Some(ItemKind::Pending),
                        line_no,
                        &mut items,
                        &mut seen_keys,
                        &mut skipped,
                    );
                }
            }
        }
    }

    if title.is_empty() {
        let fb = fallback_title
            .trim()
            .trim_end_matches(".md")
            .trim_end_matches(".markdown");
        title = if fb.is_empty() {
            "새 게임 기획 문서".to_string()
        } else {
            truncate_chars(fb, 100)
        };
    }

    let review_count = items.iter().filter(|i| i.kind == ItemKind::Review).count();
    let pending_count = items.iter().filter(|i| i.kind == ItemKind::Pending).count();
    let done_count = items.iter().filter(|i| i.is_done).count();
    let note_count = items
        .iter()
        .filter(|i| i.note.as_deref().is_some_and(|n| !n.is_empty()))
        .count();

    ParsedPrd {
        title,
        items,
        review_count,
        pending_count,
        done_count,
        note_count,
        estimated_tokens,
        token_band,
        sections,
        skipped,
    }
}

#[allow(clippy::too_many_arguments)]
fn push_parsed_line(
    raw: &str,
    is_done: bool,
    section: &str,
    forced_kind: Option<ItemKind>,
    line_no: usize,
    items: &mut Vec<ParsedItem>,
    seen: &mut HashSet<String>,
    skipped: &mut Vec<SkippedLine>,
) {
    if items.len() >= MAX_ITEMS {
        skipped.push(SkippedLine {
            line: line_no,
            reason: "문서당 최대 500개 초과".to_string(),
            preview: truncate_chars(raw.trim(), 48),
        });
        return;
    }

    let mut body = raw.trim().to_string();
    let mut kind = forced_kind.unwrap_or_else(|| {
        if is_pending_section(section) {
            ItemKind::Pending
        } else {
            ItemKind::Review
        }
    });

    if let Some(r) = body.strip_prefix("[미결]") {
        kind = ItemKind::Pending;
        body = r.trim().to_string();
    } else if let Some(r) = body.strip_prefix("[검토]") {
        kind = ItemKind::Review;
        body = r.trim().to_string();
    }

    let (code, clean_title) = extract_leading_code(&body);
    if clean_title.is_empty() {
        return;
    }
    if clean_title.chars().count() > MAX_TITLE {
        skipped.push(SkippedLine {
            line: line_no,
            reason: "항목 제목 200자 초과".to_string(),
            preview: truncate_chars(&clean_title, 48),
        });
        return;
    }

    let key = item_key(code.as_deref(), &clean_title);
    if !seen.insert(key) {
        skipped.push(SkippedLine {
            line: line_no,
            reason: "중복 항목 번호 또는 제목".to_string(),
            preview: truncate_chars(&clean_title, 48),
        });
        return;
    }

    items.push(ParsedItem {
        code,
        title: clean_title,
        kind,
        is_done,
        note: None,
        section: section.to_string(),
    });
}

fn maybe_push_table_item(
    headers: &[String],
    cells: &[String],
    section: &str,
    line_no: usize,
    items: &mut Vec<ParsedItem>,
    seen: &mut HashSet<String>,
    skipped: &mut Vec<SkippedLine>,
) {
    if cells.is_empty() || items.len() >= MAX_ITEMS {
        return;
    }
    let first = cells[0].trim_matches(|c: char| c == '*' || c == '`').trim();
    let pending_sec = is_pending_section(section);
    let has_code = is_item_code(first);
    if !has_code && !pending_sec {
        return;
    }

    let find_col = |names: &[&str]| -> Option<String> {
        for (i, h) in headers.iter().enumerate() {
            if names.iter().any(|n| h.contains(n)) {
                if let Some(val) = cells.get(i) {
                    let v = val.trim();
                    if !v.is_empty() {
                        return Some(v.to_string());
                    }
                }
            }
        }
        None
    };

    let content = find_col(&[
        "요구사항",
        "할 일",
        "정하실 것",
        "미결 질문",
        "책임",
        "내용",
        "확인할 것",
        "항목",
        "설명",
    ])
    .or_else(|| {
        if has_code {
            cells.get(1).map(|s| s.trim().to_string())
        } else {
            Some(first.to_string())
        }
    })
    .unwrap_or_default();

    if content.is_empty() || content.contains("[NEEDS INPUT") && content.len() < 4 {
        return;
    }

    let prio = find_col(&["우선", "중요도"]);
    let formatted_title = match prio {
        Some(p) if p.starts_with('P') || p == "최상" || p == "상" => {
            format!("[{}] {}", p, content)
        }
        _ => content,
    };

    let note = find_col(&[
        "지금",
        "상태",
        "고를 수 있는 것",
        "제 의견",
        "의견",
        "완료의 정의",
        "인수 조건",
        "근거",
    ])
    .map(|n| truncate_chars(&n, MAX_NOTE));

    let code = if has_code {
        Some(first.to_uppercase())
    } else {
        None
    };
    let kind = if pending_sec {
        ItemKind::Pending
    } else {
        ItemKind::Review
    };
    let final_title = truncate_chars(&formatted_title, MAX_TITLE);
    let key = item_key(code.as_deref(), &final_title);
    if !seen.insert(key) {
        skipped.push(SkippedLine {
            line: line_no,
            reason: "표 안 중복 항목".to_string(),
            preview: truncate_chars(&final_title, 48),
        });
        return;
    }

    items.push(ParsedItem {
        code,
        title: final_title,
        kind,
        is_done: false,
        note,
        section: section.to_string(),
    });
}

/// 체크와 주석 상태를 보존하여 다시 올려도 동일한 규격 Markdown으로 내보내기
pub fn to_markdown(title: &str, items: &[ParsedItem]) -> String {
    let mut out = format!("# {}\n", title.trim());
    let mut by_section: Vec<(String, Vec<&ParsedItem>)> = Vec::new();

    for item in items {
        let sec = if item.section.trim().is_empty() {
            if item.kind == ItemKind::Pending {
                "미결 사항 (검토 필요)".to_string()
            } else {
                "확인할 것".to_string()
            }
        } else {
            item.section.clone()
        };
        if let Some((_, bucket)) = by_section.iter_mut().find(|(s, _)| s == &sec) {
            bucket.push(item);
        } else {
            by_section.push((sec, vec![item]));
        }
    }

    for (sec, group) in by_section {
        out.push('\n');
        out.push_str(&format!("## {}\n\n", sec));
        let sec_is_pending = is_pending_section(&sec);
        for item in group {
            let mark = if item.is_done { "x" } else { " " };
            let prefix_override = if item.kind == ItemKind::Pending && !sec_is_pending {
                "[미결] "
            } else if item.kind == ItemKind::Review && sec_is_pending {
                "[검토] "
            } else {
                ""
            };
            let code_part = match &item.code {
                Some(c) if !c.is_empty() => format!("{} ", c),
                _ => String::new(),
            };
            out.push_str(&format!(
                "- [{}] {}{}{}\n",
                mark, prefix_override, code_part, item.title
            ));
            if let Some(note) = &item.note {
                for nline in note.lines() {
                    if !nline.trim().is_empty() {
                        out.push_str(&format!("  > {}\n", nline.trim()));
                    }
                }
            }
        }
    }
    out
}

/// 4,000~10,000+ 토큰 기획 초안을 섹션 단위로 손실 없이 분할 (MCP 에이전트 청크 열람용)
pub fn chunk_concept(text: &str, max_chunk_tokens: usize) -> Vec<ConceptChunk> {
    let limit = max_chunk_tokens.max(500);
    let mut raw_sections: Vec<(String, String)> = Vec::new();
    let mut cur_heading = String::from("개요");
    let mut cur_buf = String::new();

    for line in text.lines() {
        let trimmed = line.trim();
        if (trimmed.starts_with("## ") || trimmed.starts_with("# ")) && !cur_buf.trim().is_empty() {
            raw_sections.push((cur_heading.clone(), cur_buf.clone()));
            cur_buf.clear();
            cur_heading = trimmed.trim_start_matches('#').trim().to_string();
        }
        cur_buf.push_str(line);
        cur_buf.push('\n');
    }
    if !cur_buf.trim().is_empty() {
        raw_sections.push((cur_heading, cur_buf));
    }

    let mut merged: Vec<(String, String, usize)> = Vec::new();
    for (h, body) in raw_sections {
        let t = estimate_tokens(&body);
        if let Some((last_h, last_b, last_t)) = merged.last_mut() {
            if *last_t + t <= limit {
                if !last_h.contains(&h) {
                    *last_h = format!("{} · {}", last_h, h);
                }
                last_b.push('\n');
                last_b.push_str(&body);
                *last_t += t;
                continue;
            }
        }
        merged.push((h, body, t));
    }

    let total = merged.len().max(1);
    merged
        .into_iter()
        .enumerate()
        .map(|(i, (heading, content, tokens))| ConceptChunk {
            index: i + 1,
            total,
            heading,
            tokens,
            content,
        })
        .collect()
}

/// 다중 기획 문서(PRD / GDD / 서버 PRD / 기술 PRD / ASSET / DB 정의서) 간 자동 정합성·불일치 검출기
pub fn scan_cross_doc_mismatches(docs: &[DocForScan]) -> Vec<CrossMismatch> {
    let mut out = Vec::new();
    let mut seq = 1usize;

    // 1) 코드별 우선순위(P0 / P1 / P2) 표기 충돌 탐지
    let mut prio_by_code: HashMap<String, Vec<(String, String)>> = HashMap::new();
    for d in docs {
        for item in &d.items {
            if let Some(code) = &item.code {
                let prio = if item.title.contains("[P0]") {
                    Some("P0")
                } else if item.title.contains("[P1]") {
                    Some("P1")
                } else if item.title.contains("[P2]") {
                    Some("P2")
                } else {
                    None
                };
                if let Some(p) = prio {
                    prio_by_code
                        .entry(code.clone())
                        .or_default()
                        .push((d.title.clone(), p.to_string()));
                }
            }
        }

        // 2) [NEEDS INPUT] 미해소 슬롯 검출
        for line in d.source_md.lines() {
            if line.contains("[NEEDS INPUT") {
                out.push(CrossMismatch {
                    code: format!("MM-{:02}", seq),
                    docs: d.title.clone(),
                    severity: "미결 입력".to_string(),
                    detail: format!("작가 입력 대기 항목 남아 있음: {}", truncate_chars(line.trim(), 110)),
                });
                seq += 1;
            }
        }

        // 3) 에셋 파일명 `<이름>_<가로>x<세로>.png` 규격 위반 검출
        if d.title.to_uppercase().contains("DB") || d.title.to_uppercase().contains("ASSET") {
            for token in d.source_md.split(|c: char| {
                c.is_whitespace() || matches!(c, '|' | '`' | '(' | ')' | ',' | '"' | '\'')
            }) {
                if token.ends_with(".png") && !token.contains("x") && !token.contains('/') {
                    out.push(CrossMismatch {
                        code: format!("MM-{:02}", seq),
                        docs: format!("{} ↔ ASSET 명명 규칙", d.title),
                        severity: "규격 불일치".to_string(),
                        detail: format!(
                            "파일명 `{}` 끝에 낱장 해상도 표기(예: `_48x48.png` 또는 `_24x36_4f.png`)가 없습니다.",
                            token
                        ),
                    });
                    seq += 1;
                }
            }
        }
    }

    for (code, entries) in prio_by_code {
        let distinct: HashSet<&str> = entries.iter().map(|(_, p)| p.as_str()).collect();
        if distinct.len() > 1 {
            let where_str = entries
                .iter()
                .map(|(doc, p)| format!("{}({})", doc, p))
                .collect::<Vec<_>>()
                .join(" vs ");
            out.push(CrossMismatch {
                code: format!("MM-{:02}", seq),
                docs: where_str,
                severity: "우선순위 충돌".to_string(),
                detail: format!("동일 요구사항 `{}`의 우선순위가 문서마다 다르게 적혀 있습니다.", code),
            });
            seq += 1;
        }
    }

    // 4) 다국어(영어+한국어) 규칙 vs DB 글 표 단일 언어 칸 점검
    let mentions_bilingual = docs.iter().any(|d| {
        (d.source_md.contains("영어") && d.source_md.contains("한국어"))
            || d.items.iter().any(|i| i.title.contains("영어") && i.title.contains("한국어"))
    });
    let db_doc = docs.iter().find(|d| d.title.contains("DB"));
    if mentions_bilingual {
        if let Some(db) = db_doc {
            if !db.source_md.to_lowercase().contains("text_en")
                && !db.source_md.contains("영문 칸")
                && !db.source_md.contains("영어 칸")
            {
                out.push(CrossMismatch {
                    code: format!("MM-{:02}", seq),
                    docs: format!("ASSET/PRD ↔ {}", db.title),
                    severity: "스키마 누락".to_string(),
                    detail: "인게임 다국어(영어 기본 + 한국어) 요구사항이 있으나 DB 글 표에 영문 열(`text_en`) 정의가 확인되지 않습니다.".to_string(),
                });
            }
        }
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_checklist_and_tables_and_roundtrips() {
        let md = "# 하얀감염 서버 PRD v0.2\n\n## 확인할 것\n- [ ] SV-01 [P0] 판정은 서버 한 곳에서만 계산\n  > 12-18 확인 예정\n\n| 번호 | 우선 | 요구사항 | 지금 |\n|---|---|---|---|\n| TC-08 | P0 | 데이터 팩 지문 대조 | 미구현 |\n\n## 미결 사항\n- 서버 비용 상한 결정\n";
        let parsed = parse_prd(md, "fallback");
        assert_eq!(parsed.title, "하얀감염 서버 PRD v0.2");
        assert_eq!(parsed.review_count, 2);
        assert_eq!(parsed.pending_count, 1);
        assert_eq!(parsed.items[0].code.as_deref(), Some("SV-01"));
        assert_eq!(parsed.items[0].note.as_deref(), Some("12-18 확인 예정"));
        assert_eq!(parsed.items[1].code.as_deref(), Some("TC-08"));

        let exported = to_markdown(&parsed.title, &parsed.items);
        let reparsed = parse_prd(&exported, "fallback");
        assert_eq!(reparsed.items.len(), 3);
        assert_eq!(reparsed.pending_count, 1);
    }

    #[test]
    fn estimates_tokens_and_chunks() {
        let big = format!(
            "# 대형 게임 컨셉\n\n## 1. 세계관\n{}\n\n## 2. 전투 공식\n{}\n",
            "가나다라마바사 ".repeat(700),
            "아자차카타파하 ".repeat(700)
        );
        let t = estimate_tokens(&big);
        assert!(t >= 4_000);
        assert_eq!(classify_token_band(t), TokenBand::Optimal4kTo10k);
        let chunks = chunk_concept(&big, 5_500);
        assert_eq!(chunks.len(), 2);
    }
}
