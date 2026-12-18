pub const UI_CSS: &str = include_str!("../assets/ui.css");
pub const WASM_BOOT_JS: &str = include_str!("../assets/wasm-boot.js");
pub const FORGE_HERO_JPG: &[u8] = include_bytes!("../assets/forge-hero.jpg");
pub const SPEC_WASM_BYTES: &[u8] =
    include_bytes!("../../../target/wasm32-unknown-unknown/release/spec_wasm.wasm");

pub fn render_index_html() -> &'static str {
    r##"<!DOCTYPE html>
<html lang="ko" data-theme="light">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>Forginator · 게임 기획 온톨로지 &amp; OX 결재 공방</title>
  <link rel="preconnect" href="https://fonts.googleapis.com">
  <link rel="stylesheet" href="https://fonts.googleapis.com/css2?family=JetBrains+Mono:wght@400;500&family=Noto+Sans+KR:wght@400;500;600&display=swap">
  <link rel="stylesheet" href="/assets/ui.css">
</head>
<body>
  <header class="topbar">
    <div class="brand">
      <span class="brand-mark" aria-hidden="true">
        <svg class="icon" viewBox="0 0 24 24"><path d="M4 19h16M6 15l6-10 6 10H6z"/></svg>
      </span>
      <h1 class="brand-title">Forginator<span class="brand-sub">순정 Rust 게임 기획 DB · 원격 MCP 공방</span></h1>
    </div>
    <div class="topbar-right">
      <span class="status-pill"><span class="dot" aria-hidden="true"></span><span id="wasm-status">WASM 준비 중</span></span>
      <span id="user-badge" class="status-pill" hidden><span id="user-email" class="mono"></span></span>
      <button type="button" id="theme-toggle" class="btn-quiet" aria-label="테마 전환">
        <svg class="icon" viewBox="0 0 24 24" aria-hidden="true"><path d="M12 3a9 9 0 1 0 9 9c0-.46-.04-.92-.1-1.36a5.389 5.389 0 0 1-4.4 2.26 5.403 5.403 0 0 1-3.14-9.8c-.44-.06-.9-.1-1.36-.1z"/></svg>
      </button>
      <button type="button" id="logout-btn" class="btn-quiet" hidden>로그아웃</button>
    </div>
  </header>

  <!-- 로그인 / 가입 화면 (/unslop 비대칭 도면 스플릿) -->
  <section id="auth-shell" class="auth-shell" hidden>
    <div class="auth-split">
      <div class="auth-pane">
        <div>
          <h2>어디서나 기획서를 벼리고<br>Git 반영 전에 OX로 결재합니다</h2>
          <p>모바일과 웹에서 4,000~10,000토큰 게임 PRD·GDD·에셋 명세를 작성하면, 원격 MCP와 로컬 PC CLI가 온톨로지 규칙으로 검토해 보완안을 올립니다.</p>
        </div>
        <form id="auth-form" style="display:grid;gap:12px;">
          <div class="field">
            <label for="email">이메일</label>
            <input id="email" type="email" autocomplete="username" value="author@forgi.local" required>
          </div>
          <div class="field">
            <label for="password">비밀번호 (8자 이상)</label>
            <input id="password" type="password" autocomplete="current-password" minlength="8" value="forginator1234" required>
          </div>
          <p class="hint" style="margin:0;">로컬 기본 테스트 계정이 입력되어 있습니다. 새 계정은 회원가입으로 즉시 생성됩니다.</p>
          <p id="auth-err" class="inline-err" role="alert"></p>
          <div class="row-actions">
            <button type="submit" class="btn-primary">로그인</button>
            <button type="button" id="signup-btn">회원가입</button>
          </div>
        </form>
      </div>
      <div class="auth-visual">
        <img src="/assets/forge-hero.jpg" alt="직교 타일 게임 설계 도면과 황동 제도 도구">
      </div>
    </div>
  </section>

  <!-- 메인 워크벤치 -->
  <main id="app-shell" class="workbench" hidden>
    <aside class="sidebar" aria-label="공방 메뉴 및 문서 폴더">
      <div class="nav-group">
        <div class="nav-label">작업 단계</div>
        <button type="button" class="nav-btn" data-nav="author" aria-current="page">
          <svg class="icon" viewBox="0 0 24 24" aria-hidden="true"><path d="M12 20h9M16.5 3.5a2.12 2.12 0 0 1 3 3L7 19l-4 1 1-4Z"/></svg>
          <span class="label-text">양식 집필 · 에셋 조립</span>
        </button>
        <button type="button" class="nav-btn" data-nav="docs" aria-current="false">
          <svg class="icon" viewBox="0 0 24 24" aria-hidden="true"><path d="M9 11l3 3L22 4M21 12v7a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h11"/></svg>
          <span class="label-text">문서 폴더 · 체크리스트</span>
        </button>
        <button type="button" class="nav-btn" data-nav="ox" aria-current="false">
          <svg class="icon" viewBox="0 0 24 24" aria-hidden="true"><path d="M16 3h5v5M4 20L21 3M21 16v5h-5M15 15l6 6M4 4l5 5"/></svg>
          <span class="label-text">OX 보완 결재판</span>
          <span id="nav-ox-badge" class="nav-warn"></span>
        </button>
        <button type="button" class="nav-btn" data-nav="mcp" aria-current="false">
          <svg class="icon" viewBox="0 0 24 24" aria-hidden="true"><path d="M10 13a5 5 0 0 0 7.54.54l3-3a5 5 0 0 0-7.07-7.07l-1.72 1.71M14 11a5 5 0 0 0-7.54-.54l-3 3a5 5 0 0 0 7.07 7.07l1.71-1.71"/></svg>
          <span class="label-text">원격 MCP · 로컬 워커</span>
        </button>
      </div>

      <div class="nav-group" style="border-top:1px solid var(--line);padding-top:12px;">
        <div class="nav-label">기획 문서 볼트</div>
        <div id="doc-nav-list" class="nav-group"></div>
        <label class="nav-btn" style="cursor:pointer;margin-top:4px;border:1px dashed var(--line-strong);">
          <svg class="icon" viewBox="0 0 24 24" aria-hidden="true"><path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4M17 8l-5-5-5 5M12 3v12"/></svg>
          <span class="label-text">규격 .md 파일 올리기</span>
          <input id="upload-md-input" type="file" accept=".md,.markdown,.txt" hidden>
        </label>
      </div>
    </aside>

    <div class="stage-col">
      <div id="global-msg" class="alert" role="status" hidden></div>

      <!-- 1. 양식 집필 & 에셋 프롬프트 조립 -->
      <section id="pane-author" class="card">
        <div class="card-head">
          <div>
            <h2>양식 기반 기획서 집필</h2>
            <p id="tpl-summary">직군별 표준 양식과 자동완성 문구, 검증 예시를 조합해 모바일에서도 빠르게 초안을 완성합니다.</p>
          </div>
          <div class="row-actions">
            <select id="tpl-select" aria-label="기획 문서 양식 선택"></select>
            <button type="button" id="save-draft-btn" class="btn-primary">볼트에 저장 및 항목 추출</button>
          </div>
        </div>

        <div class="gauge-box">
          <div class="gauge-top">
            <span>실시간 기획 분량 (<span id="gauge-band">초안 확장 구간</span>)</span>
            <span class="mono"><strong id="gauge-tokens">0 토큰</strong> · <span id="gauge-counts">검토 0 · 미결 0</span></span>
          </div>
          <div class="gauge-track"><div id="gauge-fill" class="gauge-fill" data-band="under"></div></div>
        </div>

        <div class="split-editor">
          <div>
            <div id="tpl-fields"></div>

            <div class="asset-banner" style="margin-top:16px;">
              <div>
                <strong style="font-size:14px;">직교 타일 에셋 프롬프트 일관성 빌더</strong>
                <p id="asset-rule-note" class="hint" style="margin:4px 0 8px;">투영법·5계층 재질·RGBA 알파 패드 규격을 고정합니다.</p>
                <select id="asset-preset-select" aria-label="에셋 시트 구조 프리셋" style="width:100%;margin-bottom:8px;"></select>
                <textarea id="asset-prompt-box" class="mono" rows="4" style="width:100%;font-size:12px;" aria-label="조립된 영문 에셋 프롬프트"></textarea>
                <div class="row-actions" style="margin-top:8px;">
                  <button type="button" id="insert-asset-btn">초안에 에셋 시트 규격 삽입</button>
                </div>
              </div>
              <img src="/assets/forge-hero.jpg" alt="직교 타일 도면 레퍼런스">
            </div>
          </div>

          <div class="field" style="align-content:start;">
            <label for="draft-md">기획서 마크다운 원문 (`# 제목`, `## 구역`, `- [ ] 코드 [P0] 내용` 규격 자동 파싱)</label>
            <textarea id="draft-md" class="mono" rows="26" style="width:100%;font-size:13.5px;"></textarea>
          </div>
        </div>
      </section>

      <!-- 2. 문서 폴더 & 체크리스트 -->
      <section id="pane-docs" class="card" hidden>
        <div class="card-head">
          <div>
            <h2 id="active-doc-title">기획 문서</h2>
            <p id="active-doc-meta" class="mono"></p>
          </div>
          <div class="row-actions">
            <a id="export-md-link" href="#" download class="btn-quiet" style="text-decoration:none;display:inline-flex;align-items:center;border:1px solid var(--line-strong);border-radius:8px;">규격 md 내려받기</a>
          </div>
        </div>

        <div class="subtabs" role="tablist">
          <button type="button" class="subtab-btn" data-subtab="items" aria-selected="true">검토 · 미결 체크리스트</button>
          <button type="button" class="subtab-btn" data-subtab="source" aria-selected="false">원본 마크다운 보기</button>
        </div>

        <div id="subtab-items">
          <form id="add-todo-form" class="row-actions" style="margin-bottom:12px;">
            <select id="new-todo-kind" aria-label="항목 종류">
              <option value="review">검토 항목</option>
              <option value="pending">미결 질문</option>
            </select>
            <input id="new-todo-title" type="text" maxlength="200" placeholder="새 요구사항 또는 미결 질문을 입력하세요" style="flex:1;min-width:220px;" required>
            <button type="submit" class="btn-primary">항목 추가</button>
          </form>

          <div class="row-actions" style="margin-bottom:12px;">
            <button type="button" class="btn-quiet" data-filter="all" aria-pressed="true">전체</button>
            <button type="button" class="btn-quiet" data-filter="review" aria-pressed="false">검토만</button>
            <button type="button" class="btn-quiet" data-filter="pending" aria-pressed="false">미결만</button>
          </div>

          <ul id="items-list" class="item-list"></ul>
        </div>

        <div id="subtab-source" hidden>
          <pre id="source-pre" class="reading-measure mono" style="padding:16px;background:var(--bg);border:1px solid var(--line);border-radius:8px;font-size:13.5px;"></pre>
        </div>
      </section>

      <!-- 3. Git 반영 전 OX 보완 결재판 -->
      <section id="pane-ox" class="card" hidden>
        <div class="card-head">
          <div>
            <h2>OX 보완 결재판 (Git 커밋 전 사전 검수)</h2>
            <p>컨텍스트가 없는 AI라도 「입력 - 온톨로지 규칙 - OX 출력」 패킷을 읽어 보완안을 올리며, 작가가 O 승인을 마친 항목만 원문과 Git 반출본에 반영됩니다.</p>
          </div>
          <select id="ox-doc-select" aria-label="결재 대상 문서 선택"></select>
        </div>

        <div style="padding:16px;background:var(--surface-alt);border:1px solid var(--line);border-radius:8px;margin-bottom:16px;display:grid;gap:12px;">
          <div class="row-actions">
            <button type="button" id="run-cloud-ontology" class="btn-primary">웹에서 즉시 온톨로지 검토 실행</button>
            <button type="button" id="run-local-cli-job">내 PC 로컬 CLI 워커로 검토 호출</button>
          </div>
          <details>
            <summary class="hint" style="cursor:pointer;margin:0;">외부 다운로드 사용자용 1회성 메모리 API 키 입력 (디스크·DB 비저장)</summary>
            <div class="row-actions" style="margin-top:8px;">
              <select id="ephemeral-provider" aria-label="모델 제공자">
                <option value="gemini">Gemini API</option>
                <option value="anthropic">Anthropic API</option>
                <option value="openai">OpenAI API</option>
              </select>
              <input id="ephemeral-api-key" type="password" autocomplete="off" placeholder="서버 .env 미설정 시 이번 요청에만 쓰고 즉시 폐기할 API 키" style="flex:1;min-width:240px;">
            </div>
          </details>
        </div>

        <div id="ox-proposals-box"></div>
      </section>

      <!-- 4. 모바일·웹 원격 MCP 커넥터 & 로컬 PC 워커 -->
      <section id="pane-mcp" class="card" hidden>
        <div class="card-head">
          <div>
            <h2>원격 HTTP MCP 커넥터 &amp; 로컬 PC CLI 브리지</h2>
            <p>모바일 환경이나 외부 에이전트(Antigravity 1시간 예약작업 · Claude CLI · 그록봇)가 캡차나 브라우저 쿠키 없이 `/mcp` 엔드포인트로 직접 출입합니다.</p>
          </div>
          <button type="button" id="issue-mcp-token" class="btn-primary">전용 MCP 터널 열쇠 발급</button>
        </div>

        <div id="mcp-token-panel" style="margin-bottom:20px;" hidden>
          <div class="field" style="margin-bottom:12px;">
            <label>발급된 본인 전용 터널 토큰 (서버 서명 봉인 · 외부 노출 주의)</label>
            <pre id="mcp-token-out" class="mono" style="padding:12px;background:var(--surface-alt);border:1px solid var(--line);border-radius:8px;overflow-x:auto;font-size:12.5px;margin:0;"></pre>
          </div>
          <div class="field">
            <label>터미널 등록 및 내 PC 로컬 CLI 워커 실행 명령</label>
            <pre id="mcp-cli-cmd" class="mono" style="padding:12px;background:var(--surface-alt);border:1px solid var(--line);border-radius:8px;overflow-x:auto;font-size:12.5px;margin:0;"></pre>
          </div>
        </div>

        <div style="border-top:1px solid var(--line);padding-top:16px;">
          <h3 style="margin:0 0 8px;font-size:16px;">내장 MCP 도구 9종 즉시 호출 시험</h3>
          <div class="row-actions" style="margin-bottom:12px;">
            <select id="mcp-tool-select" aria-label="시험할 MCP 도구 선택">
              <option value="ontology_get_mindset">ontology_get_mindset (무맥락 AI 온톨로지 그래프)</option>
              <option value="spec_list_docs">spec_list_docs (볼트 문서 및 토큰 현황)</option>
              <option value="spec_scan_mismatches">spec_scan_mismatches (다중 문서 불일치 정적 연산)</option>
              <option value="spec_poll_updates">spec_poll_updates (1시간 예약작업용 변경·반려 조회)</option>
              <option value="spec_read_concept">spec_read_concept (선택 문서 청크 읽기)</option>
              <option value="spec_export_git_ready">spec_export_git_ready (OX 승인 완료본 반출)</option>
              <option value="spec_list_templates">spec_list_templates (6대 양식 및 직교 에셋 레시피)</option>
            </select>
            <button type="button" id="test-mcp-tool-btn">MCP JSON-RPC 실행</button>
          </div>
          <pre id="mcp-console-out" class="mono" style="padding:14px;background:var(--bg);border:1px solid var(--line);border-radius:8px;max-height:360px;overflow:auto;font-size:12.5px;margin:0;">도구를 선택하고 실행을 누르면 `/mcp` JSON-RPC 2.0 실제 응답이 표시됩니다.</pre>
        </div>
      </section>
    </div>
  </main>

  <script src="/assets/wasm-boot.js"></script>
</body>
</html>"##
}
