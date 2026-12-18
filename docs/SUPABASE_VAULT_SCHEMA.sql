-- =====================================================================
-- Forginator 원격 격리 암호화 금고 스키마 (Supabase SQL Editor 실행용)
-- 백엔드 디스크(DATA_DIR)에는 API 키를 1바이트도 남기지 않고,
-- 서버 마스터 서명 열쇠(MCP_TUNNEL_SECRET)로 봉인된 암호문(bvk_...)만 보관합니다.
-- =====================================================================

create table if not exists public.forginator_key_vault (
  provider text primary key check (provider in ('gemini', 'claude')),
  sealed_bvk text not null default '',
  enabled boolean not null default true,
  env_blocked boolean not null default false,
  updated_at timestamptz not null default now()
);

-- RLS 활성화 및 일반 사용자(anon / authenticated) 정책 0개 유지:
-- 브라우저나 프론트엔드에서는 어떤 경로로도 이 테이블을 조회하거나 수정할 수 없으며,
-- 오직 개인 서버 외부 환경파일(/etc/forginator/brain.env)의 SUPABASE_VAULT_KEY 로만 접근됩니다.
alter table public.forginator_key_vault enable row level security;

revoke all on table public.forginator_key_vault from anon, authenticated;
