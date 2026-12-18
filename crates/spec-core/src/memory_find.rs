use crate::packages::SpecPackage;
use crate::parser::estimate_tokens;
use crate::templates::{sanitize_title_token, SpecTemplate};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap, HashSet};

pub const YEAR_BASE: i32 = 2026;
const DIG36: &[u8; 36] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ";

/// 0..35 정수를 36진수 한 글자('0'..'9', 'A'..'Z')로 변환합니다 (2026년='0' ~ 2061년='Z', 36년치).
pub fn encode_base36_char(val: u32) -> char {
    let idx = (val.min(35)) as usize;
    DIG36[idx] as char
}

pub fn decode_base36_char(c: char) -> Option<u32> {
    let up = c.to_ascii_uppercase();
    if up.is_ascii_digit() {
        Some((up as u8 - b'0') as u32)
    } else if up.is_ascii_uppercase() {
        Some(10 + (up as u8 - b'A') as u32)
    } else {
        None
    }
}

/// 0..1295 정수를 36진수 두 글자("00".."ZZ")로 변환합니다 (최대 1,296개 기획서 프로젝트 및 서식 코드).
pub fn encode_base36_pair(val: u32) -> String {
    let clamped = val.min(36 * 36 - 1);
    let hi = encode_base36_char(clamped / 36);
    let lo = encode_base36_char(clamped % 36);
    format!("{}{}", hi, lo)
}

pub fn decode_base36_pair(s: &str) -> Option<u32> {
    let mut chars = s.trim().chars();
    let hi = decode_base36_char(chars.next()?)?;
    let lo = decode_base36_char(chars.next()?)?;
    if chars.next().is_some() {
        return None;
    }
    Some(hi * 36 + lo)
}

/// 연도(2026 -> '0'), 프로젝트 코드(AB: "01".."ZZ"), 서식 코드(CD: "00".."06"), 일련번호(NNNN: 0001..9999)로
/// `Y-ABCDNNNN` 기억 코드를 생성합니다.
pub fn format_request_code(year: i32, project_ab: &str, template_cd: &str, serial: u32) -> String {
    let y_offset = (year - YEAR_BASE).clamp(0, 35) as u32;
    let y_char = encode_base36_char(y_offset);
    let ab = normalize_pair_code(project_ab, "01");
    let cd = normalize_pair_code(template_cd, "00");
    let nnnn = serial.clamp(1, 9999);
    format!("{}-{}{}{:04}", y_char, ab, cd, nnnn)
}

pub fn normalize_pair_code(raw: &str, fallback: &str) -> String {
    let t = raw.trim().to_ascii_uppercase();
    if decode_base36_pair(&t).is_some() {
        t
    } else {
        fallback.to_string()
    }
}

/// 순번(1, 2, ...)을 `v.0.0.01`, `v.0.0.02`, ..., `v.0.1.00` 버전 문자열로 변환합니다.
pub fn format_version_label(seq: u32) -> String {
    let s = seq.max(1);
    if s < 100 {
        format!("v.0.0.{:02}", s)
    } else {
        let minor = s / 100;
        let patch = s % 100;
        format!("v.0.{}.{:02}", minor, patch)
    }
}

/// 개별 요청서 마크다운 파일명 생성 (`0-01000001_261219_요청서-하얀감염_v.0.0.01.md`)
/// 요청서는 절대 하나의 파일로 합치지 않고 버전마다 별도 `.md`로 분리 보관합니다.
pub fn format_request_filename(
    code: &str,
    yymmdd: &str,
    project_title: &str,
    version_label: &str,
) -> String {
    let clean_title = sanitize_title_token(project_title).replace(' ', "_");
    let date_part = if yymmdd.trim().len() == 6 && yymmdd.trim().chars().all(|c| c.is_ascii_digit())
    {
        yymmdd.trim().to_string()
    } else {
        "261219".to_string()
    };
    let ver = if version_label.trim().is_empty() {
        "v.0.0.01"
    } else {
        version_label.trim()
    };
    format!(
        "{}_{}_요청서-{}_{}.md",
        code.trim(),
        date_part,
        clean_title,
        ver
    )
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RequestCodeParts {
    pub raw_code: String,
    pub year: i32,
    pub year_char: char,
    pub project_ab: String,
    pub project_index: u32,
    pub template_cd: String,
    pub template_index: u32,
    pub serial_nnnn: u32,
}

/// `0-01050003` 또는 `0-01050003_261219_요청서-하얀감염_v.0.0.03.md` / `0-01050003-261219_...`에서
/// 기억 코드 구성요소를 파싱합니다.
pub fn parse_request_code(input: &str) -> Option<RequestCodeParts> {
    let trimmed = input.trim();
    if trimmed.len() < 10 || !trimmed.is_char_boundary(10) {
        return None;
    }
    let candidate = &trimmed[..10];
    if !candidate.is_ascii() {
        return None;
    }
    let bytes = candidate.as_bytes();
    if bytes.get(1).copied()? != b'-' {
        return None;
    }
    if trimmed.len() > 10 {
        let next_ch = trimmed[10..].chars().next()?;
        if !matches!(next_ch, '_' | '-' | '.' | ' ') {
            return None;
        }
    }
    let year_char = (bytes[0] as char).to_ascii_uppercase();
    let y_offset = decode_base36_char(year_char)? as i32;
    let project_ab = candidate[2..4].to_ascii_uppercase();
    let project_index = decode_base36_pair(&project_ab)?;
    let template_cd = candidate[4..6].to_ascii_uppercase();
    let template_index = decode_base36_pair(&template_cd)?;
    let serial_nnnn: u32 = candidate[6..10].parse().ok()?;
    if serial_nnnn == 0 {
        return None;
    }
    Some(RequestCodeParts {
        raw_code: format!(
            "{}-{}{}{:04}",
            year_char, project_ab, template_cd, serial_nnnn
        ),
        year: YEAR_BASE + y_offset,
        year_char,
        project_ab,
        project_index,
        template_cd,
        template_index,
        serial_nnnn,
    })
}

/// 요청서가 생성하거나 변경시킨 기획서(00~06) 연결 기록
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LinkedSpecChange {
    pub doc_id: i64,
    pub template_cd: String,
    pub doc_title: String,
    pub version_label: String,
    /// "created" | "updated" | "ox_proposed"
    pub mode: String,
    pub changed_sections: Vec<String>,
    pub section_excerpt_md: String,
}

/// 코드는 오직 요청서에만 부여되며, 요청서가 검색되면 그 요청서가 변경시킨 기획서 구역을 함께 복원합니다.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemoryRequestSheet {
    pub code: String,
    pub file_name: String,
    pub project_ab: String,
    pub project_title: String,
    pub package_id: String,
    pub template_cd: String,
    pub serial_nnnn: u32,
    pub version_label: String,
    pub yymmdd: String,
    /// "draft" (임시저장) | "applied" (본문 반영 완료) | "ox_pending" (OX 검토 상정됨)
    pub status: String,
    pub prose_md: String,
    #[serde(default)]
    pub ai_summary: String,
    #[serde(default)]
    pub linked_changes: Vec<LinkedSpecChange>,
    pub created_at: String,
    pub updated_at: String,
}

pub fn render_request_sheet_markdown(sheet: &MemoryRequestSheet) -> String {
    let mut out = String::new();
    out.push_str(&format!(
        "# {} · 요청서-{} ({})\n\n",
        sheet.code, sheet.project_title, sheet.version_label
    ));
    out.push_str("| 항목 | 값 |\n|---|---|\n");
    out.push_str(&format!("| 기억 코드 | `{}` |\n", sheet.code));
    out.push_str(&format!("| 보관 파일명 | `{}` |\n", sheet.file_name));
    out.push_str(&format!(
        "| 프로젝트 코드(AB) | `{}` ({}) |\n",
        sheet.project_ab, sheet.project_title
    ));
    out.push_str(&format!(
        "| 대상 서식 코드(CD) | `{}` (패키지 `{}`) |\n",
        sheet.template_cd, sheet.package_id
    ));
    out.push_str(&format!("| 버전 / 상태 | `{}` / `{}` |\n", sheet.version_label, sheet.status));
    out.push_str(&format!("| 기록 시각 | `{}` |\n\n", sheet.updated_at));

    out.push_str("## 작성자 산문 요청 원문\n\n");
    out.push_str(sheet.prose_md.trim());
    out.push_str("\n\n");

    if !sheet.ai_summary.trim().is_empty() {
        out.push_str("## AI 반영 요약\n\n");
        out.push_str(sheet.ai_summary.trim());
        out.push_str("\n\n");
    }

    if !sheet.linked_changes.is_empty() {
        out.push_str("## 연결된 기획서 변경 내역\n\n");
        for ch in &sheet.linked_changes {
            out.push_str(&format!(
                "- **[{}] {}** (`doc_id={}`, `{}`, `{}`): {}\n",
                ch.template_cd,
                ch.doc_title,
                ch.doc_id,
                ch.version_label,
                ch.mode,
                if ch.changed_sections.is_empty() {
                    "전체 초안".to_string()
                } else {
                    ch.changed_sections.join(", ")
                }
            ));
        }
    }
    out
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LinkedSectionBundle {
    pub doc_id: i64,
    pub template_cd: String,
    pub doc_title: String,
    pub version_label: String,
    pub mode: String,
    pub matched_sections: Vec<String>,
    pub excerpt_md: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemorySearchHit {
    pub round: usize,
    pub score: f64,
    pub code: String,
    pub file_name: String,
    pub project_ab: String,
    pub project_title: String,
    pub template_cd: String,
    pub version_label: String,
    pub status: String,
    pub matched_terms: Vec<String>,
    pub matched_window: String,
    pub request_prose_md: String,
    pub ai_summary: String,
    pub linked_specs: Vec<LinkedSectionBundle>,
    pub bundle_tokens: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemorySearchReport {
    pub query: String,
    pub extracted_terms: Vec<String>,
    pub unknown_terms: Vec<String>,
    pub rounds_executed: usize,
    pub total_indexed_requests: usize,
    pub used_tokens: usize,
    pub budget_tokens: usize,
    pub hits: Vec<MemorySearchHit>,
    pub recovered_context_md: String,
}

// ── `_작가공방` gongbang_find (v2.8.0.11) 원리 순정 Rust 이식 ───────────
// AI가 임의로 검색어를 지어내지 않고, 사용자의 자연어 질문/산문을 그대로 넣어
// 정규화 -> 조사/어미/받침 스테밍 -> 말뭉치 접두어 백오프 -> 복합어 결합 ->
// 4갈래 RRF(3줄 윈도우 IDF + 문서 TF-IDF + 희귀어 df<=3 + 절 분해)로 1~3차 선별 후
// 약 1만 토큰 예산 안에서 [매칭된 요청서 + 연결된 기획서 구역]을 함께 복원합니다.

pub fn norm_compact(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(|c| c.to_lowercase())
        .collect()
}

const PARTICLES: &[&str] = &[
    "에서는", "으로는", "에게는", "까지도", "부터는", "만으로", "이라는", "라고는", "에서의",
    "으로의", "과의", "와의", "에는", "에서", "에게", "으로", "로는", "에도", "까지", "부터",
    "마다", "처럼", "보다", "이나", "이란", "만의", "은", "는", "이", "가", "을", "를", "에",
    "로", "와", "과", "랑", "도", "만", "의", "나", "란",
];

const ENDINGS: &[&str] = &[
    "했는지", "했었나", "했었지", "알려줘", "찾아줘", "보여줘", "해줄래", "할까요", "인가요",
    "인지요", "됐는지", "되는지", "있는지", "없는지", "했어", "했나", "했지", "했음", "인가",
    "인지", "일까", "할까", "해줘", "있나", "있어", "없나", "없어", "되나", "됐나", "됐어",
    "하는", "하던", "했던", "하기", "해서", "하고", "하며", "하면", "니까", "거든", "잖아",
    "된", "될", "할",
];

const STOP_WORDS: &[&str] = &[
    "이거", "그거", "저거", "무엇", "어떤", "어떻게", "어디", "언제", "누가", "왜", "뭐", "뭔가",
    "관련", "내용", "부분", "확인", "질문", "답변", "좀", "다시", "지금", "우리", "내가", "에서",
    "그리고", "그런데", "그러면", "그래서", "하지만", "또는",
];

/// 한글 음절의 받침(ㄴ=4, ㄹ=8, ㅁ=16, ㅂ=17) 제거 및 `해 -> 하` 어간 복원
fn hangul_stem_candidates(word: &str) -> Vec<String> {
    let mut out = vec![word.to_string()];
    let chars: Vec<char> = word.chars().collect();
    if chars.len() < 2 {
        return out;
    }
    let last = chars[chars.len() - 1];
    let prefix: String = chars[..chars.len() - 1].iter().collect();

    if last == '해' || last == '했' {
        out.push(format!("{}하", prefix));
    }

    let code = last as u32;
    if (0xAC00..=0xD7A3).contains(&code) {
        let offset = code - 0xAC00;
        let jong = offset % 28;
        if matches!(jong, 4 | 8 | 16 | 17) {
            if let Some(base_ch) = char::from_u32(code - jong) {
                out.push(format!("{}{}", prefix, base_ch));
            }
        }
    }
    out
}

fn strip_korean_affixes(raw: &str) -> Vec<String> {
    let mut base = raw.trim().to_lowercase();
    if base.chars().count() < 2 {
        return if base.is_empty() {
            Vec::new()
        } else {
            vec![base]
        };
    }

    let mut results = Vec::new();
    results.push(norm_compact(&base));

    for end in ENDINGS {
        if base.ends_with(end) && base.chars().count() > end.chars().count() + 1 {
            let cut_len = base.len() - end.len();
            base.truncate(cut_len);
            results.push(norm_compact(&base));
            break;
        }
    }

    for part in PARTICLES {
        if base.ends_with(part) && base.chars().count() > part.chars().count() + 1 {
            let stripped = &base[..base.len() - part.len()];
            results.push(norm_compact(stripped));
            for st in hangul_stem_candidates(stripped) {
                results.push(norm_compact(&st));
            }
            break;
        }
    }

    for st in hangul_stem_candidates(&base) {
        results.push(norm_compact(&st));
    }

    results.retain(|s| s.chars().count() >= 2 && !STOP_WORDS.contains(&s.as_str()));
    let mut uniq = Vec::new();
    for r in results {
        if !uniq.contains(&r) {
            uniq.push(r);
        }
    }
    uniq
}

fn char_bigrams(s: &str) -> Vec<String> {
    let ch: Vec<char> = s.chars().collect();
    if ch.len() < 2 {
        return Vec::new();
    }
    (0..ch.len() - 1)
        .map(|i| format!("{}{}", ch[i], ch[i + 1]))
        .collect()
}

/// 말뭉치(요청서 정규화 본문 목록)를 바탕으로 자연어 질의에서 유효 검색어와 미등재 낱말(unknown)을 추출합니다.
pub fn extract_query_terms(
    query: &str,
    sheet_norms: &[String],
) -> (Vec<String>, Vec<String>, HashMap<String, usize>) {
    let raw_tokens: Vec<String> = query
        .split(|c: char| {
            !(c.is_alphanumeric() || c == '-' || c == '_' || c == '.')
        })
        .map(|s| s.trim().trim_matches(|c| c == '.' || c == '-' || c == '_'))
        .filter(|s| s.chars().count() >= 2)
        .map(|s| s.to_string())
        .collect();

    let count_df = |term: &str| -> usize {
        if term.is_empty() {
            return 0;
        }
        sheet_norms.iter().filter(|doc| doc.contains(term)).count()
    };

    let mut chosen_terms: Vec<String> = Vec::new();
    let mut unknown_terms: Vec<String> = Vec::new();
    let mut df_map: HashMap<String, usize> = HashMap::new();
    let mut clean_roots: Vec<String> = Vec::new();

    for tok in &raw_tokens {
        let compact_raw = norm_compact(tok);
        if compact_raw.chars().count() < 2 || STOP_WORDS.contains(&compact_raw.as_str()) {
            continue;
        }

        // 기억 코드(`0-01050002`) 또는 요구사항 ID(`TC-08`, `SV-02`) 직접 매칭 우선
        if parse_request_code(tok).is_some() {
            let df = count_df(&compact_raw);
            df_map.insert(compact_raw.clone(), df);
            if !chosen_terms.contains(&compact_raw) {
                chosen_terms.push(compact_raw.clone());
            }
            continue;
        }

        let candidates = strip_korean_affixes(tok);
        if let Some(first_root) = candidates.last().or_else(|| candidates.first()) {
            clean_roots.push(first_root.clone());
        }

        let mut matched: Option<(String, usize)> = None;
        for cand in &candidates {
            let df = count_df(cand);
            if df > 0 {
                matched = Some((cand.clone(), df));
                break;
            }
        }

        // 말뭉치 접두어 백오프(Prefix Backoff): 예) `통과했었` -> `통과`
        if matched.is_none() {
            if let Some(base) = candidates.first() {
                let chs: Vec<char> = base.chars().collect();
                if chs.len() >= 3 {
                    for cut in (2..chs.len()).rev() {
                        let sub: String = chs[..cut].iter().collect();
                        if STOP_WORDS.contains(&sub.as_str()) {
                            continue;
                        }
                        let df = count_df(&sub);
                        if df > 0 {
                            matched = Some((sub, df));
                            break;
                        }
                    }
                }
            }
        }

        if let Some((term, df)) = matched {
            df_map.insert(term.clone(), df);
            if !chosen_terms.contains(&term) {
                chosen_terms.push(term);
            }
        } else {
            // 4글자 이상 미등재 단어는 문자 2-gram 75% 이상 겹침 시 부분 검색어로 구제하고, 아니면 unknown 기록
            let probe = candidates.last().unwrap_or(&compact_raw);
            let bgs = char_bigrams(probe);
            if probe.chars().count() >= 4 && !bgs.is_empty() {
                let hit_bgs: Vec<String> = bgs
                    .iter()
                    .filter(|bg| count_df(bg) > 0)
                    .cloned()
                    .collect();
                if hit_bgs.len() * 4 >= bgs.len() * 3 {
                    for bg in hit_bgs {
                        let df = count_df(&bg);
                        df_map.insert(bg.clone(), df);
                        if !chosen_terms.contains(&bg) {
                            chosen_terms.push(bg);
                        }
                    }
                } else if !unknown_terms.contains(tok) {
                    unknown_terms.push(tok.clone());
                }
            } else if !sheet_norms.is_empty() && !unknown_terms.contains(tok) {
                unknown_terms.push(tok.clone());
            }
        }
    }

    // 인접 2단어·3단어 복합어 결합 (`시야` + `필터링` -> `시야필터링`, `데이터` + `지문` -> `데이터지문`)
    if clean_roots.len() >= 2 {
        for i in 0..clean_roots.len() - 1 {
            let joined2 = format!("{}{}", clean_roots[i], clean_roots[i + 1]);
            if joined2.chars().count() >= 3 {
                let df = count_df(&joined2);
                if df > 0 && !chosen_terms.contains(&joined2) {
                    df_map.insert(joined2.clone(), df);
                    chosen_terms.push(joined2);
                }
            }
            if i + 2 < clean_roots.len() {
                let joined3 = format!(
                    "{}{}{}",
                    clean_roots[i],
                    clean_roots[i + 1],
                    clean_roots[i + 2]
                );
                let df = count_df(&joined3);
                if df > 0 && !chosen_terms.contains(&joined3) {
                    df_map.insert(joined3.clone(), df);
                    chosen_terms.push(joined3);
                }
            }
        }
    }

    (chosen_terms, unknown_terms, df_map)
}

fn split_clauses(query: &str) -> Vec<String> {
    let mut normalized = query.to_string();
    for conj in ["그리고", "그런데", "그러면", "근데", "그럼", "면서", "는데", "하고"] {
        normalized = normalized.replace(conj, "|");
    }
    normalized
        .split(|c| matches!(c, '?' | '.' | ',' | ';' | '\n' | '|'))
        .map(|s| s.trim().to_string())
        .filter(|s| s.chars().count() >= 3)
        .collect()
}

fn is_numeric_intent(query: &str) -> bool {
    ["몇", "얼마", "수식", "공식", "배율", "만분율", "버전", "토큰", "초", "칸", "번호"]
        .iter()
        .any(|kw| query.contains(kw))
}

/// 마크다운 문서에서 특정 구역(`## ...`) 또는 검색어가 적중한 구역을 추출합니다.
pub fn extract_matching_sections(
    source_md: &str,
    target_headings: &[String],
    terms: &[String],
    max_chars: usize,
) -> (Vec<String>, String) {
    let mut sections: Vec<(String, String)> = Vec::new();
    let mut cur_head = "개요".to_string();
    let mut cur_body = String::new();

    for line in source_md.lines() {
        let trimmed = line.trim_start();
        if let Some(rest) = trimmed.strip_prefix("## ") {
            if !cur_body.trim().is_empty() {
                sections.push((cur_head.clone(), cur_body.trim().to_string()));
            }
            cur_head = rest.trim().to_string();
            cur_body.clear();
        } else {
            cur_body.push_str(line);
            cur_body.push('\n');
        }
    }
    if !cur_body.trim().is_empty() {
        sections.push((cur_head, cur_body.trim().to_string()));
    }

    let wanted_norms: Vec<String> = target_headings.iter().map(|h| norm_compact(h)).collect();
    let mut picked_heads = Vec::new();
    let mut out = String::new();

    for (head, body) in &sections {
        let h_norm = norm_compact(head);
        let b_norm = norm_compact(body);
        let matches_head = !wanted_norms.is_empty()
            && wanted_norms
                .iter()
                .any(|w| !w.is_empty() && (h_norm.contains(w) || w.contains(&h_norm)));
        let matches_term = terms
            .iter()
            .any(|t| h_norm.contains(t) || b_norm.contains(t));

        if matches_head || matches_term {
            let chunk = format!("### {}\n{}\n\n", head, body);
            if out.chars().count() + chunk.chars().count() <= max_chars || out.is_empty() {
                picked_heads.push(head.clone());
                let remaining = max_chars.saturating_sub(out.chars().count());
                let clipped: String = chunk.chars().take(remaining).collect();
                out.push_str(&clipped);
            }
        }
    }

    if out.is_empty() {
        let fallback: String = source_md.chars().take(max_chars).collect();
        if let Some((h, _)) = sections.first() {
            picked_heads.push(h.clone());
        }
        out = fallback;
    }

    (picked_heads, out.trim().to_string())
}

/// 1~3차 키워드 선별 기반 요청서 기억보관소 검색 엔진
/// 코드는 요청서에서만 받으며, 요청서가 검색되면 그 요청서가 변경시킨 기획서(00~06) 내용을 한 묶음으로 함께 읽어들입니다.
pub fn search_request_memory(
    query: &str,
    sheets: &[MemoryRequestSheet],
    live_docs: &[(i64, String, String)], // (doc_id, title, source_md)
    project_ab_filter: Option<&str>,
    max_rounds: usize,
    budget_tokens: usize,
) -> MemorySearchReport {
    let rounds = max_rounds.clamp(1, 3);
    let budget = budget_tokens.clamp(1_500, 30_000);

    let filtered_sheets: Vec<&MemoryRequestSheet> = sheets
        .iter()
        .filter(|s| {
            project_ab_filter
                .filter(|ab| !ab.trim().is_empty())
                .is_none_or(|ab| s.project_ab.eq_ignore_ascii_case(ab.trim()))
        })
        .collect();

    let total_n = filtered_sheets.len();
    if total_n == 0 {
        return MemorySearchReport {
            query: query.to_string(),
            extracted_terms: Vec::new(),
            unknown_terms: Vec::new(),
            rounds_executed: rounds,
            total_indexed_requests: 0,
            used_tokens: 0,
            budget_tokens: budget,
            hits: Vec::new(),
            recovered_context_md: "저장된 요청서 기억 기록이 아직 없습니다.".into(),
        };
    }

    // 각 요청서의 검색 대상 텍스트 (코드 + 제목 + 버전 + 산문 원문 + AI 요약 + 변경 구역명)
    let sheet_search_texts: Vec<String> = filtered_sheets
        .iter()
        .map(|s| {
            let changed_titles: Vec<String> = s
                .linked_changes
                .iter()
                .flat_map(|c| {
                    let mut v = vec![c.doc_title.clone()];
                    v.extend(c.changed_sections.clone());
                    v
                })
                .collect();
            format!(
                "{} {} {} {} {}\n{}\n{}\n{}",
                s.code,
                s.file_name,
                s.project_title,
                s.version_label,
                s.template_cd,
                s.prose_md,
                s.ai_summary,
                changed_titles.join(" ")
            )
        })
        .collect();

    let sheet_norms: Vec<String> = sheet_search_texts.iter().map(|t| norm_compact(t)).collect();
    let (terms, unknown_terms, df_map) = extract_query_terms(query, &sheet_norms);

    let idf_of = |term: &str| -> f64 {
        let df = *df_map.get(term).unwrap_or(&0) as f64;
        ((total_n as f64 + 1.0) / (df + 0.5)).ln() + 1.0
    };

    let numeric_boost = is_numeric_intent(query);

    // 1) Ranker A: 3줄 슬라이딩 윈도우 IDF 점수
    let mut line_scores: Vec<(usize, f64, String)> = Vec::with_capacity(total_n);
    for (idx, full_txt) in sheet_search_texts.iter().enumerate() {
        let lines: Vec<&str> = full_txt
            .lines()
            .map(|l| l.trim())
            .filter(|l| !l.is_empty())
            .collect();
        let mut best_win_score = 0.0_f64;
        let mut best_win_text = String::new();

        for i in 0..lines.len() {
            let start = i.saturating_sub(1);
            let end = (i + 2).min(lines.len());
            let win_raw = lines[start..end].join(" / ");
            let win_norm = norm_compact(&win_raw);
            let mut matched_cnt = 0usize;
            let mut idf_sum = 0.0;
            for t in &terms {
                if win_norm.contains(t) {
                    matched_cnt += 1;
                    idf_sum += idf_of(t);
                }
            }
            if matched_cnt > 0 {
                let mut sc = idf_sum * (1.0 + 0.5 * matched_cnt as f64);
                if numeric_boost && win_raw.chars().any(|c| c.is_ascii_digit()) {
                    sc *= 1.25;
                }
                if sc > best_win_score {
                    best_win_score = sc;
                    best_win_text = win_raw.chars().take(220).collect();
                }
            }
        }
        line_scores.push((idx, best_win_score, best_win_text));
    }

    // 2) Ranker B: 요청서 전체 TF-IDF + 코드/제목 정확 일치 가산
    let q_norm = norm_compact(query);
    let mut sheet_scores: Vec<(usize, f64, Vec<String>)> = Vec::with_capacity(total_n);
    for (idx, norm_doc) in sheet_norms.iter().enumerate() {
        let sheet = filtered_sheets[idx];
        let mut sc = 0.0;
        let mut hit_terms = Vec::new();
        for t in &terms {
            let tf = norm_doc.matches(t.as_str()).count();
            if tf > 0 {
                hit_terms.push(t.clone());
                sc += idf_of(t) * (1.0 + (tf as f64).ln());
            }
        }
        if !q_norm.is_empty() && norm_compact(&sheet.code) == q_norm {
            sc += 25.0;
        } else if norm_compact(&sheet.project_title).len() >= 2
            && q_norm.contains(&norm_compact(&sheet.project_title))
        {
            sc += 3.0;
        }
        sheet_scores.push((idx, sc, hit_terms));
    }

    // 3) Ranker C: 희귀 핵심어(1 <= df <= 3) 우선 라운드
    let rare_terms: Vec<&String> = terms
        .iter()
        .filter(|t| {
            let df = *df_map.get(*t).unwrap_or(&0);
            (1..=3).contains(&df)
        })
        .collect();
    let mut rare_scores: Vec<(usize, f64)> = (0..total_n)
        .map(|idx| {
            let norm_doc = &sheet_norms[idx];
            let sc: f64 = rare_terms
                .iter()
                .filter(|t| norm_doc.contains(t.as_str()))
                .map(|t| idf_of(t) * 1.5)
                .sum();
            (idx, sc)
        })
        .collect();

    // 4) Ranker D: 복합 질문 절 분리(Clause Split) 서브쿼리
    let clauses = split_clauses(query);
    let mut clause_scores: Vec<(usize, f64)> = vec![(0, 0.0); total_n];
    for (idx, item) in clause_scores.iter_mut().enumerate() {
        item.0 = idx;
    }
    if clauses.len() >= 2 {
        for cl in &clauses {
            let (cl_terms, _, _) = extract_query_terms(cl, &sheet_norms);
            for (idx, norm_doc) in sheet_norms.iter().enumerate() {
                let matched = cl_terms
                    .iter()
                    .filter(|t| norm_doc.contains(t.as_str()))
                    .count();
                if matched > 0 {
                    clause_scores[idx].1 += matched as f64 / (cl_terms.len().max(1) as f64);
                }
            }
        }
    }

    // RRF (Reciprocal Rank Fusion: sum 1 / (8 + rank))
    let mut rrf_totals: Vec<f64> = vec![0.0; total_n];

    let mut add_rrf = |ranked: Vec<(usize, f64)>| {
        for (rank, (idx, val)) in ranked.into_iter().enumerate() {
            if val > 0.0 {
                rrf_totals[idx] += 1.0 / (8.0 + (rank as f64 + 1.0));
            }
        }
    };

    let mut r_a: Vec<(usize, f64)> = line_scores.iter().map(|(i, s, _)| (*i, *s)).collect();
    r_a.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    add_rrf(r_a);

    let mut r_b: Vec<(usize, f64)> = sheet_scores.iter().map(|(i, s, _)| (*i, *s)).collect();
    r_b.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    add_rrf(r_b);

    if rounds >= 2 {
        rare_scores.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
        add_rrf(rare_scores);
    }
    if rounds >= 3 && clauses.len() >= 2 {
        clause_scores.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
        add_rrf(clause_scores);
    }

    // 검색어 적중이 0건일 때(예: 빈 질의 또는 일반 최근 맥락 조회)는 최신 일련번호 순으로 복원
    let any_positive = rrf_totals.iter().any(|&v| v > 0.0);
    let mut final_order: Vec<(usize, f64)> = (0..total_n)
        .map(|i| {
            let score = if any_positive {
                rrf_totals[i]
            } else {
                0.01 * (filtered_sheets[i].serial_nnnn as f64)
            };
            (i, score)
        })
        .filter(|(_, sc)| *sc > 0.0)
        .collect();

    final_order.sort_by(|a, b| {
        b.1.partial_cmp(&a.1)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| {
                filtered_sheets[b.0]
                    .serial_nnnn
                    .cmp(&filtered_sheets[a.0].serial_nnnn)
            })
    });

    let max_hits = match rounds {
        1 => 2,
        2 => 4,
        _ => 7,
    };

    let live_doc_map: HashMap<i64, &(i64, String, String)> =
        live_docs.iter().map(|d| (d.0, d)).collect();

    let mut hits = Vec::new();
    let mut used_tokens = 0usize;
    let mut context_md = String::new();

    for (pos, (idx, score)) in final_order.into_iter().take(max_hits).enumerate() {
        let round_num = if pos < 2 {
            1
        } else if pos < 4 {
            2
        } else {
            3
        };
        if round_num > rounds {
            break;
        }

        let sheet = filtered_sheets[idx];
        let matched_window = line_scores[idx].2.clone();
        let matched_terms = sheet_scores[idx].2.clone();

        // 연결된 기획서 구역 복원 (실시간 문서가 존재하면 최신 구역과 요청 시점 스냅샷을 결합)
        let mut linked_specs = Vec::new();
        for ch in &sheet.linked_changes {
            let (matched_secs, excerpt) = if let Some((_, live_title, live_md)) =
                live_doc_map.get(&ch.doc_id)
            {
                let (secs, ex) =
                    extract_matching_sections(live_md, &ch.changed_sections, &terms, 2_200);
                (
                    if secs.is_empty() {
                        ch.changed_sections.clone()
                    } else {
                        secs
                    },
                    format!("<!-- 현재 문서: {} -->\n{}", live_title, ex),
                )
            } else {
                (
                    ch.changed_sections.clone(),
                    ch.section_excerpt_md.chars().take(2_200).collect(),
                )
            };

            linked_specs.push(LinkedSectionBundle {
                doc_id: ch.doc_id,
                template_cd: ch.template_cd.clone(),
                doc_title: ch.doc_title.clone(),
                version_label: ch.version_label.clone(),
                mode: ch.mode.clone(),
                matched_sections: matched_secs,
                excerpt_md: excerpt,
            });
        }

        let mut block = format!(
            "## [{}차 포집 · {}] {} ({})\n- 요청서 파일: `{}`\n- 작성자 요청 원문:\n{}\n",
            round_num,
            sheet.code,
            sheet.project_title,
            sheet.version_label,
            sheet.file_name,
            sheet.prose_md.trim()
        );
        if !sheet.ai_summary.trim().is_empty() {
            block.push_str(&format!("- 반영 요약: {}\n", sheet.ai_summary.trim()));
        }
        for ls in &linked_specs {
            block.push_str(&format!(
                "\n### 연결 기획서 [{}] {} ({})\n{}\n",
                ls.template_cd, ls.doc_title, ls.version_label, ls.excerpt_md
            ));
        }
        block.push_str("\n---\n");

        let block_tokens = estimate_tokens(&block);
        if !hits.is_empty() && used_tokens + block_tokens > budget {
            break;
        }

        used_tokens += block_tokens;
        context_md.push_str(&block);

        hits.push(MemorySearchHit {
            round: round_num,
            score: (score * 1000.0).round() / 1000.0,
            code: sheet.code.clone(),
            file_name: sheet.file_name.clone(),
            project_ab: sheet.project_ab.clone(),
            project_title: sheet.project_title.clone(),
            template_cd: sheet.template_cd.clone(),
            version_label: sheet.version_label.clone(),
            status: sheet.status.clone(),
            matched_terms,
            matched_window,
            request_prose_md: sheet.prose_md.clone(),
            ai_summary: sheet.ai_summary.clone(),
            linked_specs,
            bundle_tokens: block_tokens,
        });
    }

    if !unknown_terms.is_empty() {
        context_md.push_str(&format!(
            "\n> 참고(기록 미등재 낱말): {} — 추측하지 않고 확인된 요청서만 복원했습니다.\n",
            unknown_terms.join(", ")
        ));
    }

    MemorySearchReport {
        query: query.to_string(),
        extracted_terms: terms,
        unknown_terms,
        rounds_executed: rounds,
        total_indexed_requests: total_n,
        used_tokens,
        budget_tokens: budget,
        hits,
        recovered_context_md: context_md.trim().to_string(),
    }
}

/// 외부 AI 키나 CLI가 아직 등록되지 않은 환경에서도 산문 요청서를 분석해
/// 선택한 템플릿(00~06) 규격에 맞춘 체계적 마크다운 초안을 즉시 조립하는 결정론적 합성기
pub fn synthesize_template_draft_from_prose(
    pkg: &SpecPackage,
    tpl: &SpecTemplate,
    project_title: &str,
    version_label: &str,
    request_code: &str,
    prose: &str,
    sibling_versions: &[(String, String, String, String)], // (cd, doc_title, version, status)
) -> String {
    let doc_heading = tpl.format_doc_title(project_title, version_label, "초안");
    let prose_lines: Vec<&str> = prose
        .lines()
        .map(|l| l.trim())
        .filter(|l| !l.is_empty())
        .collect();

    let mut out = String::new();
    out.push_str(&format!("# {}\n\n", doc_heading));
    out.push_str("| 문서 메타데이터 | 내용 |\n|---|---|\n");
    out.push_str(&format!("| 패키지 / 서식 코드 | `{}` / `CD={}` |\n", pkg.name, tpl.code));
    out.push_str(&format!("| 담당 역할 | {} |\n", tpl.role));
    out.push_str(&format!("| 기준 요청서 코드 | `{}` (`{}`) |\n", request_code, version_label));
    out.push_str(&format!("| 권장 분량 | {} |\n\n", tpl.target_tokens));

    if tpl.code == "00" {
        out.push_str("## 01~06 하위 문서 버전 현황 및 최신 반영 요약\n\n");
        out.push_str("| 코드 | 문서명 | 현재 버전 | 상태 | 최근 반영 요청서 |\n|---|---|---|---|---|\n");
        if sibling_versions.is_empty() {
            for sub in pkg.templates.iter().filter(|t| t.code != "00") {
                out.push_str(&format!(
                    "| {} | {} | {} | 초안 | `{}` |\n",
                    sub.code,
                    sub.format_doc_title(project_title, version_label, "초안"),
                    version_label,
                    request_code
                ));
            }
        } else {
            for (cd, dtitle, ver, st) in sibling_versions {
                out.push_str(&format!(
                    "| {} | {} | {} | {} | `{}` |\n",
                    cd, dtitle, ver, st, request_code
                ));
            }
        }
        out.push('\n');
    }

    // 산문 문장들을 의미 키워드에 따라 템플릿 각 구역에 배분
    let mut unresolved_questions: BTreeSet<String> = BTreeSet::new();
    for l in &prose_lines {
        if l.contains('?') || l.contains("고민") || l.contains("미정") || l.contains("검토") {
            unresolved_questions.insert((*l).to_string());
        }
    }

    for (f_idx, field) in tpl.fields.iter().enumerate() {
        if tpl.code == "00" && field.key == "version_matrix" {
            for ac in &field.autocomplete {
                out.push_str(&format!("{}\n", ac));
            }
            out.push('\n');
            continue;
        }

        out.push_str(&format!("## {}\n\n", field.heading));

        // 작성자 산문에서 해당 구역 제목 단어와 겹치거나 순서에 맞는 핵심 의도 반영
        let h_tokens: HashSet<String> = field
            .heading
            .split(|c: char| !c.is_alphanumeric())
            .filter(|w| w.chars().count() >= 2)
            .map(norm_compact)
            .collect();

        let mut matched_prose: Vec<&str> = prose_lines
            .iter()
            .copied()
            .filter(|line| {
                let ln = norm_compact(line);
                h_tokens.iter().any(|ht| !ht.is_empty() && ln.contains(ht))
            })
            .take(3)
            .collect();

        if matched_prose.is_empty() && !prose_lines.is_empty() {
            let pick = prose_lines[f_idx % prose_lines.len()];
            matched_prose.push(pick);
        }

        if !matched_prose.is_empty() {
            out.push_str("### 요청서 기획 의도 반영\n");
            for (m_idx, mp) in matched_prose.into_iter().enumerate() {
                let clean = mp.trim_start_matches(['-', '*', '•', ' ']);
                out.push_str(&format!(
                    "- [ ] RQ-{}{:02}-{} [P0] [{} 반영] {}\n",
                    tpl.code,
                    f_idx + 1,
                    m_idx + 1,
                    project_title,
                    clean
                ));
            }
            out.push('\n');
        }

        for ac in &field.autocomplete {
            out.push_str(&format!("{}\n", ac));
        }
        out.push('\n');

        if !field.example.trim().is_empty() {
            out.push_str(&format!("{}\n\n", field.example.trim()));
        }
    }

    if !unresolved_questions.is_empty() {
        out.push_str("## 요청서에서 추출된 미결 확인 사항\n\n");
        for q in unresolved_questions.into_iter().take(5) {
            out.push_str(&format!(
                "- [ ] [미결] [NEEDS INPUT] {}\n",
                q.trim_start_matches(['-', '*', ' '])
            ));
        }
        out.push('\n');
    }

    out.trim().to_string()
}

/// 01~06 개별 문서가 생성·수정되었을 때 `00_개요 및 개발자노트` 문서의 버전 현황표를 자동으로 동기화합니다.
pub fn sync_overview_matrix_markdown(
    existing_overview_md: &str,
    pkg: &SpecPackage,
    project_title: &str,
    overview_version: &str,
    request_code: &str,
    request_summary_line: &str,
    sibling_versions: &[(String, String, String, String)], // (cd, doc_title, version, status)
) -> String {
    let Some(ov_tpl) = pkg.templates.iter().find(|t| t.code == "00") else {
        return existing_overview_md.to_string();
    };
    let new_title = ov_tpl.format_doc_title(project_title, overview_version, "초안");

    let mut table = String::from("| 코드 | 문서명 | 현재 버전 | 상태 | 최근 반영 요청서 |\n|---|---|---|---|---|\n");
    for (cd, dtitle, ver, st) in sibling_versions {
        if cd == "00" {
            continue;
        }
        table.push_str(&format!(
            "| {} | {} | {} | {} | `{}` |\n",
            cd, dtitle, ver, st, request_code
        ));
    }

    if existing_overview_md.trim().is_empty() {
        return synthesize_template_draft_from_prose(
            pkg,
            ov_tpl,
            project_title,
            overview_version,
            request_code,
            request_summary_line,
            sibling_versions,
        );
    }

    // 기존 개요 문서의 첫 `# 제목`과 버전 매트릭스 표를 갱신하고 하단 개발자 노트에 최신 요청 이력 한 줄을 추가
    let mut lines_out: Vec<String> = Vec::new();
    let mut replaced_title = false;
    let mut in_old_matrix = false;
    let mut matrix_inserted = false;

    for line in existing_overview_md.lines() {
        let trimmed = line.trim();
        if !replaced_title && trimmed.starts_with("# ") {
            lines_out.push(format!("# {}", new_title));
            replaced_title = true;
            continue;
        }
        if trimmed.starts_with("| 코드 |") && !matrix_inserted {
            in_old_matrix = true;
            lines_out.push(table.trim_end().to_string());
            matrix_inserted = true;
            continue;
        }
        if in_old_matrix {
            if trimmed.starts_with('|') {
                continue;
            } else {
                in_old_matrix = false;
            }
        }
        lines_out.push(line.to_string());
    }

    if !matrix_inserted {
        lines_out.insert(
            replaced_title as usize,
            format!(
                "\n## 01~06 하위 문서 버전 현황 및 최신 반영 요약\n\n{}\n",
                table.trim_end()
            ),
        );
    }

    let note_entry = format!(
        "- `{}` (`{}`): {}",
        request_code,
        overview_version,
        request_summary_line
            .lines()
            .next()
            .unwrap_or("요청서 반영")
            .chars()
            .take(120)
            .collect::<String>()
    );
    if !existing_overview_md.contains(request_code) {
        lines_out.push(String::new());
        lines_out.push(note_entry);
    }

    lines_out.join("\n").trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::packages::game_studio_package;

    #[test]
    fn base36_code_encodes_36_years_and_1296_projects() {
        assert_eq!(encode_base36_char(0), '0');
        assert_eq!(encode_base36_char(1), '1');
        assert_eq!(encode_base36_char(35), 'Z');
        assert_eq!(encode_base36_pair(0), "00");
        assert_eq!(encode_base36_pair(1), "01");
        assert_eq!(encode_base36_pair(35), "0Z");
        assert_eq!(encode_base36_pair(36), "10");
        assert_eq!(encode_base36_pair(1295), "ZZ");
        assert_eq!(decode_base36_pair("ZZ"), Some(1295));

        let code = format_request_code(2026, "01", "05", 1);
        assert_eq!(code, "0-01050001");
        let fname = format_request_filename(&code, "261219", "하얀감염", "v.0.0.01");
        assert_eq!(fname, "0-01050001_261219_요청서-하얀감염_v.0.0.01.md");

        let parsed = parse_request_code(&fname).expect("valid request code");
        assert_eq!(parsed.year, 2026);
        assert_eq!(parsed.project_ab, "01");
        assert_eq!(parsed.template_cd, "05");
        assert_eq!(parsed.serial_nnnn, 1);
    }

    #[test]
    fn multi_round_memory_search_recovers_request_and_linked_spec() {
        let sheets = vec![
            MemoryRequestSheet {
                code: "0-01020001".into(),
                file_name: "0-01020001_261219_요청서-하얀감염_v.0.0.01.md".into(),
                project_ab: "01".into(),
                project_title: "하얀감염".into(),
                package_id: "game-studio".into(),
                template_cd: "02".into(),
                serial_nnnn: 1,
                version_label: "v.0.0.01".into(),
                yymmdd: "261219".into(),
                status: "applied".into(),
                prose_md: "세이브 파일은 임시 파일에 쓰고 SHA-256 데이터 지문(TC-08)으로 변조 클라이언트를 막아줘.".into(),
                ai_summary: "02_서버PRD에 원자적 세이브 및 TC-08 데이터 지문 검증 반영".into(),
                linked_changes: vec![LinkedSpecChange {
                    doc_id: 12,
                    template_cd: "02".into(),
                    doc_title: "02_서버PRD_하얀감염_v.0.0.01(초안)".into(),
                    version_label: "v.0.0.01".into(),
                    mode: "created".into(),
                    changed_sections: vec!["1. 헤드리스 시뮬레이션 분리 · 원자적 세이브 · 데이터 지문 (TC-01~16)".into()],
                    section_excerpt_md: "- [ ] TC-08 [P0] 마스터 CSV SHA-256 지문 대조".into(),
                }],
                created_at: "2026-12-19T00:00:00Z".into(),
                updated_at: "2026-12-19T00:00:00Z".into(),
            },
            MemoryRequestSheet {
                code: "0-01040002".into(),
                file_name: "0-01040002_261219_요청서-하얀감염_v.0.0.02.md".into(),
                project_ab: "01".into(),
                project_title: "하얀감염".into(),
                package_id: "game-studio".into(),
                template_cd: "04".into(),
                serial_nnnn: 2,
                version_label: "v.0.0.02".into(),
                yymmdd: "261219".into(),
                status: "applied".into(),
                prose_md: "능력치 합산은 만분율 10000 고정소수점 공식으로 하고 적 AI 17종 원거리 A형 근접 전환을 넣어줘.".into(),
                ai_summary: "04_GDD 만분율 수식 및 적 AI 17종 패턴 반영".into(),
                linked_changes: vec![LinkedSpecChange {
                    doc_id: 14,
                    template_cd: "04".into(),
                    doc_title: "04_GDD_하얀감염_v.0.0.02(초안)".into(),
                    version_label: "v.0.0.02".into(),
                    mode: "updated".into(),
                    changed_sections: vec!["1. 고정소수점 만분율(10000) 능력치 합산 공식 및 성장 곡선".into()],
                    section_excerpt_md: "Const = ((base + equip_val) * ((10000 + equip_pct) / 10000) + buff_val)".into(),
                }],
                created_at: "2026-12-19T01:00:00Z".into(),
                updated_at: "2026-12-19T01:00:00Z".into(),
            },
        ];

        let live_docs = vec![(
            12,
            "02_서버PRD_하얀감염_v.0.0.01(초안)".to_string(),
            "# 02_서버PRD\n\n## 1. 헤드리스 시뮬레이션 분리 · 원자적 세이브 · 데이터 지문 (TC-01~16)\n- [ ] TC-08 [P0] 마스터 CSV SHA-256 데이터 지문을 대조해 변조 클라이언트를 차단한다.".to_string(),
        )];

        let rep = search_request_memory(
            "데이터 지문으로 변조 클라이언트 막기로 한 거 어디에 어떻게 정했었지?",
            &sheets,
            &live_docs,
            Some("01"),
            3,
            10_000,
        );
        assert!(!rep.hits.is_empty());
        assert_eq!(rep.hits[0].code, "0-01020001");
        assert_eq!(rep.hits[0].linked_specs.len(), 1);
        assert!(rep.recovered_context_md.contains("TC-08"));
    }

    #[test]
    fn game_package_has_00_through_06_templates() {
        let pkg = game_studio_package();
        let codes: Vec<&str> = pkg.templates.iter().map(|t| t.code.as_str()).collect();
        assert_eq!(codes, vec!["00", "01", "02", "03", "04", "05", "06"]);
    }
}
