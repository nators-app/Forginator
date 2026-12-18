pub mod ontology;
pub mod ox;
pub mod packages;
pub mod parser;
pub mod templates;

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
    general_project_package, sample_custom_package_json, validate_custom_package,
    web_service_package, SpecPackage,
};
pub use parser::{
    chunk_concept, classify_token_band, estimate_tokens, item_key, parse_prd,
    scan_cross_doc_mismatches, to_markdown, ConceptChunk, CrossMismatch, DocForScan, ItemKind,
    ParsedItem, ParsedPrd, SkippedLine, TokenBand,
};
pub use templates::{
    all_templates, compose_asset_prompt, find_template, orthogonal_tile_presets,
    victorian_factorio_presets, AssetPreset, AssetPromptParams, SpecTemplate, TemplateField,
};
