use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OxDecision {
    Pending,
    Approved,
    Rejected,
}

impl OxDecision {
    pub fn symbol(&self) -> &'static str {
        match self {
            OxDecision::Pending => "대기",
            OxDecision::Approved => "O",
            OxDecision::Rejected => "X",
        }
    }
}

/// 작가공방 결재판(작가 책상)의 경량 웹 단위:
/// 원문 배경 -> AI 보완안 -> 승인(O) 시 반영 / 반려(X) 시 유지 및 작가의 말
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OxPatchItem {
    pub id: String,
    pub section: String,
    pub code: Option<String>,
    pub summary: String,
    pub before_text: String,
    pub after_text: String,
    pub if_approved: String,
    pub if_rejected: String,
    pub decision: OxDecision,
    pub author_note: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OxProposal {
    pub proposal_id: String,
    pub doc_id: i64,
    pub doc_title: String,
    pub agent_name: String,
    pub created_at: String,
    pub proposed_full_md: Option<String>,
    pub items: Vec<OxPatchItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OxVerdictSummary {
    pub total: usize,
    pub approved_o: usize,
    pub rejected_x: usize,
    pub pending: usize,
    pub git_ready: bool,
}

impl OxProposal {
    pub fn summary(&self) -> OxVerdictSummary {
        let total = self.items.len();
        let approved_o = self
            .items
            .iter()
            .filter(|i| i.decision == OxDecision::Approved)
            .count();
        let rejected_x = self
            .items
            .iter()
            .filter(|i| i.decision == OxDecision::Rejected)
            .count();
        let pending = total.saturating_sub(approved_o + rejected_x);
        OxVerdictSummary {
            total,
            approved_o,
            rejected_x,
            pending,
            git_ready: total > 0 && pending == 0 && rejected_x == 0,
        }
    }

    /// 승인(O)된 항목만 원본 Markdown에 안전하게 반영
    pub fn apply_approved_to(&self, current_md: &str) -> String {
        if self.summary().git_ready {
            if let Some(full) = &self.proposed_full_md {
                if !full.trim().is_empty() {
                    return strip_embedded_ox(full);
                }
            }
        }
        let mut out = strip_embedded_ox(current_md);
        for item in &self.items {
            if item.decision == OxDecision::Approved {
                if !item.before_text.trim().is_empty() && out.contains(item.before_text.trim()) {
                    out = out.replacen(item.before_text.trim(), item.after_text.trim(), 1);
                } else {
                    out.push_str(&format!(
                        "\n\n## {} (OX 승인 반영)\n{}\n",
                        item.section.trim(),
                        item.after_text.trim()
                    ));
                }
            }
        }
        out
    }
}

const OX_MARKER_START: &str = "<!-- OX_PROPOSALS_JSON:";
const OX_MARKER_END: &str = ":END_OX_PROPOSALS -->";

/// 별도 테이블 마이그레이션 없이도 기존 Supabase `prd_docs.source_md` 안에 OX 결재판을 무손실 보관
pub fn embed_ox_proposals(clean_md: &str, proposals: &[OxProposal]) -> String {
    let base = strip_embedded_ox(clean_md);
    if proposals.is_empty() {
        return base;
    }
    let Ok(json) = serde_json::to_string(proposals) else {
        return base;
    };
    let safe_json = json.replace("-->", "--\\u003e");
    format!(
        "{}\n\n{}{}{}\n",
        base.trim_end(),
        OX_MARKER_START,
        safe_json,
        OX_MARKER_END
    )
}

pub fn extract_ox_proposals(raw_md: &str) -> (String, Vec<OxProposal>) {
    let Some(start) = raw_md.find(OX_MARKER_START) else {
        return (raw_md.to_string(), Vec::new());
    };
    let rest = &raw_md[start + OX_MARKER_START.len()..];
    let Some(end_rel) = rest.find(OX_MARKER_END) else {
        return (raw_md.to_string(), Vec::new());
    };
    let json_str = rest[..end_rel].replace("--\\u003e", "-->");
    let proposals: Vec<OxProposal> = serde_json::from_str(&json_str).unwrap_or_default();
    let clean = raw_md[..start].trim_end().to_string();
    (clean, proposals)
}

pub fn strip_embedded_ox(raw_md: &str) -> String {
    extract_ox_proposals(raw_md).0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embeds_and_extracts_ox_without_corrupting_md() {
        let md = "# 직교 타일 자동화 표준 PRD\n\n## 코어 루프\n- [ ] CL-01 채집 -> 제련";
        let prop = OxProposal {
            proposal_id: "ox-1".into(),
            doc_id: 1,
            doc_title: "직교 타일 자동화 표준 PRD".into(),
            agent_name: "Antigravity CLI".into(),
            created_at: "2026-12-18T15:00:00Z".into(),
            proposed_full_md: None,
            items: vec![OxPatchItem {
                id: "OX-01".into(),
                section: "코어 루프".into(),
                code: Some("CL-01".into()),
                summary: "1단계 제련 주기 수치 명시".into(),
                before_text: "- [ ] CL-01 채집 -> 제련".into(),
                after_text: "- [ ] CL-01 원광석(2)+연료(1) -> 제련로 6초 -> 금속괴(1)".into(),
                if_approved: "코어 루프 표와 GDD 생산 체인 수치가 일치함".into(),
                if_rejected: "기존 추상 흐름 유지".into(),
                decision: OxDecision::Approved,
                author_note: Some("6초 기준 승인".into()),
            }],
        };
        let packed = embed_ox_proposals(md, &[prop]);
        let (clean, list) = extract_ox_proposals(&packed);
        assert_eq!(clean, md);
        assert_eq!(list.len(), 1);
        let applied = list[0].apply_approved_to(&clean);
        assert!(applied.contains("제련로 6초"));
    }
}
