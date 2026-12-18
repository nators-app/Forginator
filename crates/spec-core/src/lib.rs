pub mod memory_find;
pub mod ontology;
pub mod ox;
pub mod packages;
pub mod parser;
pub mod templates;

pub use memory_find::{
    decode_base36_char, decode_base36_pair, encode_base36_char, encode_base36_pair,
    extract_matching_sections, extract_query_terms, format_request_code, format_request_filename,
    format_version_label, norm_compact, normalize_pair_code, parse_request_code,
    render_request_sheet_markdown, search_request_memory, sync_overview_matrix_markdown,
    synthesize_template_draft_from_prose, LinkedSectionBundle, LinkedSpecChange,
    MemoryRequestSheet, MemorySearchHit, MemorySearchReport, RequestCodeParts, YEAR_BASE,
};
pub use ontology::{
    build_ontology_packet, build_ontology_packet_for_package, deterministic_ontology_review,
    standard_game_ontology_graph, OntologyEntityRule, OntologyPacket,
};
pub use ox::{
    embed_ox_proposals, extract_ox_proposals, strip_embedded_ox, OxDecision, OxPatchItem,
    OxProposal, OxVerdictSummary,
};
pub use packages::{
    builtin_packages, default_hard_rules, find_builtin_package, game_studio_package,
    general_project_package, normalize_package_template_codes, sample_custom_package_json,
    validate_custom_package, web_service_package, SpecPackage,
};
pub use parser::{
    chunk_concept, classify_token_band, estimate_tokens, item_key, parse_prd,
    scan_cross_doc_mismatches, to_markdown, ConceptChunk, CrossMismatch, DocForScan, ItemKind,
    ParsedItem, ParsedPrd, SkippedLine, TokenBand,
};
pub use templates::{
    all_templates, compose_asset_prompt, find_template, orthogonal_tile_presets,
    sanitize_title_token, AssetPreset, AssetPromptParams, SpecTemplate, TemplateField,
};
