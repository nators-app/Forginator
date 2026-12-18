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
  <meta name="viewport" content="width=device-width, initial-scale=1, viewport-fit=cover">
  <title>Forginator · 패키지형 기획서 정리 &amp; OX 검토 MCP</title>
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
      <h1 class="brand-title">Forginator<span class="brand-sub">패키지형 기획서 정리 · OX 검토 MCP</span></h1>
    </div>
    <div class="topbar-right">
      <span class="status-pill"><span class="dot" aria-hidden="true"></span><span id="wasm-status">WASM 준비 중</span></span>
      <span id="vault-lock-badge" class="status-pill" hidden>폐쇄형 인증 잠금</span>
      <span id="user-badge" class="status-pill" hidden><span id="user-email" class="mono"></span></span>
      <button type="button" id="theme-toggle" class="btn-quiet" aria-label="화면 테마 전환">
        <svg class="icon" viewBox="0 0 24 24" aria-hidden="true"><path d="M12 3a9 9 0 1 0 9 9c0-.46-.04-.92-.1-1.36a5.389 5.389 0 0 1-4.4 2.26 5.403 5.403 0 0 1-3.14-9.8c-.44-.06-.9-.1-1.36-.1z"/></svg>
      </button>
      <button type="button" id="logout-btn" class="btn-quiet" hidden>로그아웃</button>
    </div>
  </header>

  <!-- 로그인 / 초기 오너 설정 화면 -->
  <section id="auth-shell" class="auth-shell" hidden>
    <div class="auth-split">
      <div class="auth-pane">
        <div>
          <h2>웹과 폰에서 기획서를 적고<br>수정안은 OX로 골라 반영합니다</h2>
          <p>게임(PRD·GDD·에셋)부터 웹 서비스·일반 사업까지 패키지 양식을 골라 초안을 적으면, 서버에 연결된 Gemini·Claude가 기준표로 검토해 수정안을 정리합니다.</p>
        </div>
        <form id="auth-form" class="auth-form">
          <div class="field">
            <label for="email">이메일</label>
            <input id="email" type="email" inputmode="email" autocomplete="username" placeholder="본인 계정 이메일 입력" required>
          </div>
          <div class="field">
            <label for="password">비밀번호 (8자 이상)</label>
            <input id="password" type="password" autocomplete="current-password" minlength="8" placeholder="비밀번호 8자 이상" required>
          </div>
          <p id="auth-gate-hint" class="hint auth-hint">폐쇄형 기획서 저장소입니다. 인증된 계정만 문서를 열람하거나 내려받을 수 있습니다.</p>
          <p id="auth-err" class="inline-err" role="alert"></p>
          <div class="auth-actions">
            <button type="submit" id="login-submit-btn" class="btn-primary">로그인</button>
            <button type="button" id="signup-btn" hidden>초기 오너 계정 등록</button>
          </div>
        </form>
      </div>
      <div class="auth-visual">
        <img src="/assets/forge-hero.jpg" alt="직교 타일 설계 도면과 황동 제도 도구">
      </div>
    </div>
  </section>

  <!-- 메인 작업 공간 -->
  <main id="app-shell" class="workbench" hidden>
    <!-- 데스크톱 좌측 사이드바 (768px 이하에서는 숨기고 상단 문서 바 + 하단 4탭 바로 전환) -->
    <aside class="sidebar" aria-label="작업 메뉴 및 내 기획 문서">
      <div class="nav-group">
        <div class="nav-label">작업 단계</div>
        <button type="button" class="nav-btn" data-nav="author" aria-current="page">
          <svg class="icon" viewBox="0 0 24 24" aria-hidden="true"><path d="M12 20h9M16.5 3.5a2.12 2.12 0 0 1 3 3L7 19l-4 1 1-4Z"/></svg>
          <span class="label-text">기획서 작성</span>
        </button>
        <button type="button" class="nav-btn" data-nav="docs" aria-current="false">
          <svg class="icon" viewBox="0 0 24 24" aria-hidden="true"><path d="M9 11l3 3L22 4M21 12v7a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h11"/></svg>
          <span class="label-text">문서 · 체크리스트</span>
        </button>
        <button type="button" class="nav-btn" data-nav="ox" aria-current="false">
          <svg class="icon" viewBox="0 0 24 24" aria-hidden="true"><path d="M16 3h5v5M4 20L21 3M21 16v5h-5M15 15l6 6M4 4l5 5"/></svg>
          <span class="label-text">OX 수정안 검토</span>
          <span id="nav-ox-badge" class="nav-warn"></span>
        </button>
        <button type="button" class="nav-btn" data-nav="mcp" aria-current="false">
          <svg class="icon" viewBox="0 0 24 24" aria-hidden="true"><path d="M10 13a5 5 0 0 0 7.54.54l3-3a5 5 0 0 0-7.07-7.07l-1.72 1.71M14 11a5 5 0 0 0-7.54-.54l-3 3a5 5 0 0 0 7.07 7.07l1.71-1.71"/></svg>
          <span class="label-text">두뇌 · MCP 연결</span>
        </button>
      </div>

      <div class="nav-group sidebar-docs-section">
        <div class="nav-label">내 기획 문서</div>
        <div id="doc-nav-list" class="nav-group"></div>
        <label class="nav-btn upload-trigger">
          <svg class="icon" viewBox="0 0 24 24" aria-hidden="true"><path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4M17 8l-5-5-5 5M12 3v12"/></svg>
          <span class="label-text">.md 파일 불러오기</span>
          <input id="upload-md-input" type="file" accept=".md,.markdown,.txt" hidden>
        </label>
      </div>
    </aside>

    <div class="stage-col">
      <!-- 모바일 전용 상단 압축 문서 선택 바 (768px 이하에서만 표시) -->
      <div class="mobile-doc-bar" aria-label="모바일 기획 문서 선택">
        <select id="mobile-doc-select" aria-label="내 기획 문서 선택"></select>
        <label class="mobile-upload-btn">
          <svg class="icon" viewBox="0 0 24 24" aria-hidden="true"><path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4M17 8l-5-5-5 5M12 3v12"/></svg>
          <span>.md 추가</span>
          <input id="mobile-upload-md-input" type="file" accept=".md,.markdown,.txt" hidden>
        </label>
      </div>

      <div id="global-msg" class="alert" role="status" hidden></div>

      <!-- 1. 기획서 작성 & 패키지 선택 -->
      <section id="pane-author" class="card">
        <div class="card-head">
          <div>
            <h2>기획서 작성</h2>
            <p id="tpl-summary">패키지와 문서 양식을 고르고 예시 문구를 눌러 초안을 채웁니다</p>
          </div>
          <div class="author-toolbar">
            <select id="pkg-select" aria-label="기획 패키지 선택"></select>
            <select id="tpl-select" aria-label="문서 양식 선택"></select>
            <button type="button" id="save-draft-btn" class="btn-primary">저장 후 체크리스트 추출</button>
          </div>
        </div>

        <details class="pkg-drawer">
          <summary>새 기획 패키지 포맷(.json) 추가 · 다른 분야 양식 확장</summary>
          <div class="pkg-drawer-body">
            <p class="hint">게임 외에 영상·출판·공모전·하드웨어 등 원하는 분야의 양식과 검토 기준표를 JSON 패키지로 만들어 등록하면 즉시 전환됩니다.</p>
            <textarea id="custom-pkg-json" class="mono" rows="6" aria-label="기획 패키지 JSON 정의" placeholder="SpecPackage JSON 포맷 입력"></textarea>
            <div class="row-actions">
              <button type="button" id="load-sample-pkg-btn">예시 패키지 포맷 채우기</button>
              <label class="btn-inline-file">
                <span>.json 파일 읽기</span>
                <input id="upload-pkg-input" type="file" accept=".json" hidden>
              </label>
              <button type="button" id="install-pkg-btn" class="btn-primary">패키지 등록</button>
            </div>
          </div>
        </details>

        <div class="gauge-box">
          <div class="gauge-top">
            <span>문서 분량 · <span id="gauge-band">초안 단계 (4,000토큰 미만)</span></span>
            <span class="mono"><strong id="gauge-tokens">0 토큰</strong> · <span id="gauge-counts">검토 0 · 미결 0</span></span>
          </div>
          <div class="gauge-track"><div id="gauge-fill" class="gauge-fill" data-band="under"></div></div>
        </div>

        <div class="split-editor">
          <div>
            <div id="tpl-fields"></div>

            <div id="asset-builder-box" class="asset-banner">
              <div>
                <strong class="banner-title">타일 에셋 프롬프트 조합기</strong>
                <p id="asset-rule-note" class="hint banner-hint">카메라 각도, 5가지 재질, 투명 배경 조건을 고정해 프롬프트를 만듭니다</p>
                <select id="asset-preset-select" aria-label="에셋 시트 예시 선택" class="full-select"></select>
                <textarea id="asset-prompt-box" class="mono full-textarea" rows="4" aria-label="조합된 영문 에셋 프롬프트"></textarea>
                <div class="row-actions" style="margin-top:8px;">
                  <button type="button" id="insert-asset-btn">본문에 프롬프트 넣기</button>
                </div>
              </div>
              <img src="/assets/forge-hero.jpg" alt="직교 타일 도면 레퍼런스">
            </div>
          </div>

          <div class="field editor-col">
            <label for="draft-md">기획서 마크다운 원문 (<code># 제목</code>, <code>## 구역</code>, <code>- [ ] 코드 [P0] 내용</code> 자동 분류)</label>
            <textarea id="draft-md" class="mono editor-textarea" rows="22"></textarea>
          </div>
        </div>
      </section>

      <!-- 2. 문서 · 체크리스트 -->
      <section id="pane-docs" class="card" hidden>
        <div class="card-head">
          <div>
            <h2 id="active-doc-title">기획 문서</h2>
            <p id="active-doc-meta" class="mono"></p>
          </div>
          <div class="row-actions">
            <a id="export-md-link" href="#" download class="btn-link-outline">.md 내려받기</a>
          </div>
        </div>

        <div class="subtabs" role="tablist">
          <button type="button" class="subtab-btn" data-subtab="items" aria-selected="true">검토 · 미결 체크리스트</button>
          <button type="button" class="subtab-btn" data-subtab="source" aria-selected="false">원본 마크다운 보기</button>
        </div>

        <div id="subtab-items">
          <form id="add-todo-form" class="todo-add-form">
            <select id="new-todo-kind" aria-label="항목 종류">
              <option value="review">검토 항목</option>
              <option value="pending">미결 질문</option>
            </select>
            <input id="new-todo-title" type="text" maxlength="200" placeholder="추가할 요구사항이나 미결 질문을 적어 주세요" required>
            <button type="submit" class="btn-primary">항목 추가</button>
          </form>

          <div class="row-actions filter-bar">
            <button type="button" class="btn-quiet" data-filter="all" aria-pressed="true">전체</button>
            <button type="button" class="btn-quiet" data-filter="review" aria-pressed="false">검토만</button>
            <button type="button" class="btn-quiet" data-filter="pending" aria-pressed="false">미결만</button>
          </div>

          <ul id="items-list" class="item-list"></ul>
        </div>

        <div id="subtab-source" hidden>
          <pre id="source-pre" class="reading-measure mono source-box"></pre>
        </div>
      </section>

      <!-- 3. Git 반영 전 OX 수정안 검토 & Gemini/Claude 3단 두뇌 선택 -->
      <section id="pane-ox" class="card" hidden>
        <div class="card-head">
          <div>
            <h2>OX 수정안 검토</h2>
            <p>이전 대화 기억이 없는 AI도 문서에 연결된 패키지 기준표만 읽고 수정안을 냅니다. O로 승인한 항목만 원문에 반영됩니다.</p>
          </div>
          <select id="ox-doc-select" aria-label="검토 대상 문서 선택"></select>
        </div>

        <div class="brain-console">
          <div class="brain-grid">
            <div class="field">
              <label for="brain-family">대분류 · 두뇌 계열</label>
              <select id="brain-family">
                <option value="gemini">Gemini (Gemini CLI · API)</option>
                <option value="claude" selected>Claude (Claude CLI · API)</option>
              </select>
            </div>
            <div class="field">
              <label for="brain-model">중분류 · 세부 모델</label>
              <select id="brain-model"></select>
            </div>
            <div class="field">
              <label for="brain-effort">소분류 · 추론 강도</label>
              <select id="brain-effort"></select>
            </div>
          </div>

          <div class="brain-meta-bar">
            <span id="brain-server-readiness" class="mono">폐쇄형 서버 격리 두뇌 · 키 외부 노출 없음</span>
            <code id="brain-cli-preview" class="mono">claude -p --model sonnet --effort high</code>
          </div>

          <div class="brain-actions">
            <button type="button" id="run-cloud-ontology" class="btn-primary">선택한 두뇌로 바로 검토</button>
            <button type="button" id="run-local-cli-job">내 PC 워커로 보내기</button>
          </div>
        </div>

        <div id="ox-proposals-box"></div>
      </section>

      <!-- 4. 두뇌 · 원격 MCP 연결 -->
      <section id="pane-mcp" class="card" hidden>
        <div class="card-head">
          <div>
            <h2>원격 MCP 연결 · 내 PC 워커</h2>
            <p>폰이나 외부 CLI에서 브라우저 쿠키·캡차 없이 전용 열쇠 하나로 <code>/mcp</code> 주소에 바로 연결합니다</p>
          </div>
          <button type="button" id="issue-mcp-token" class="btn-primary">전용 MCP 열쇠 발급</button>
        </div>

        <div id="mcp-token-panel" class="mcp-token-panel" hidden>
          <div class="field">
            <label>발급된 본인 전용 연결 열쇠 (외부 공유 금지)</label>
            <pre id="mcp-token-out" class="mono code-block"></pre>
          </div>
          <div class="field">
            <label>원격 MCP 등록 및 내 PC 로컬 CLI 워커 실행 명령</label>
            <pre id="mcp-cli-cmd" class="mono code-block"></pre>
          </div>
        </div>

        <div class="mcp-test-section">
          <h3>내장 MCP 도구 11종 바로 실행</h3>
          <div class="mcp-test-bar">
            <select id="mcp-tool-select" aria-label="실행할 MCP 도구 선택">
              <option value="spec_list_packages">spec_list_packages (설치된 기획 패키지 목록 및 포맷)</option>
              <option value="ontology_get_mindset">ontology_get_mindset (패키지별 검토 기준표 패킷)</option>
              <option value="spec_list_docs">spec_list_docs (내 기획 문서 및 토큰 현황)</option>
              <option value="spec_scan_mismatches">spec_scan_mismatches (문서 간 수치·명명 충돌 검사)</option>
              <option value="spec_poll_updates">spec_poll_updates (최근 변경 및 반려 메모 조회)</option>
              <option value="spec_read_concept">spec_read_concept (선택 문서 구역별 읽기)</option>
              <option value="spec_export_git_ready">spec_export_git_ready (OX 승인 반영본 내보내기)</option>
              <option value="spec_list_templates">spec_list_templates (패키지별 양식 및 에셋 예시)</option>
            </select>
            <button type="button" id="test-mcp-tool-btn">MCP JSON-RPC 실행</button>
          </div>
          <pre id="mcp-console-out" class="mono console-out">도구를 고르고 실행을 누르면 /mcp JSON-RPC 2.0 응답이 여기에 표시됩니다.</pre>
        </div>
      </section>
    </div>
  </main>

  <!-- 스마트폰 좁은 화면 전용 하단 고정 4탭 네비게이션 (768px 이하에서만 표시) -->
  <nav id="mobile-bottom-nav" class="mobile-bottom-nav" aria-label="모바일 하단 작업 메뉴" hidden>
    <button type="button" class="mob-tab" data-nav="author" aria-current="page">
      <svg class="icon" viewBox="0 0 24 24" aria-hidden="true"><path d="M12 20h9M16.5 3.5a2.12 2.12 0 0 1 3 3L7 19l-4 1 1-4Z"/></svg>
      <span>기획 작성</span>
    </button>
    <button type="button" class="mob-tab" data-nav="docs" aria-current="false">
      <svg class="icon" viewBox="0 0 24 24" aria-hidden="true"><path d="M9 11l3 3L22 4M21 12v7a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h11"/></svg>
      <span>문서·체크</span>
    </button>
    <button type="button" class="mob-tab" data-nav="ox" aria-current="false">
      <svg class="icon" viewBox="0 0 24 24" aria-hidden="true"><path d="M16 3h5v5M4 20L21 3M21 16v5h-5M15 15l6 6M4 4l5 5"/></svg>
      <span>OX 검토<em id="mob-ox-badge" class="mob-badge"></em></span>
    </button>
    <button type="button" class="mob-tab" data-nav="mcp" aria-current="false">
      <svg class="icon" viewBox="0 0 24 24" aria-hidden="true"><path d="M10 13a5 5 0 0 0 7.54.54l3-3a5 5 0 0 0-7.07-7.07l-1.72 1.71M14 11a5 5 0 0 0-7.54-.54l-3 3a5 5 0 0 0 7.07 7.07l1.71-1.71"/></svg>
      <span>두뇌·MCP</span>
    </button>
  </nav>

  <script src="/assets/wasm-boot.js"></script>
</body>
</html>"##
}
