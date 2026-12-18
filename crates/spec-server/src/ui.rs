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
            <p class="hint">게임 외에 영상·출판·공모전·하드웨어 등 원하는 분야의 양식과 검토 기준표를 JSON 패키지로 만들어 등록하면 00_개요와 36진수 서식 코드(CD)가 자동 부여되어 전환됩니다.</p>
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

        <!-- 빨간 네모: 기획서 작성방 (36진수 코드 요청서 분리 보관 + 5줄 단위 자동 확장 대화창 + 1~3차 기억검색) -->
        <div id="authoring-room" class="authoring-room" aria-label="기획서 작성방 및 산문 요청서">
          <div class="authoring-room-head">
            <div>
              <div class="authoring-title-row">
                <h3>기획서 작성방</h3>
                <span id="req-code-pill" class="mono code-pill">0-01000001</span>
                <span id="req-status-tag" class="tag">초안 작성 중</span>
              </div>
              <p id="req-file-preview" class="hint mono authoring-file-hint">0-01000001_261219_요청서-신규_기획_프로젝트_v.0.0.01.md</p>
            </div>
            <div class="authoring-project-bar">
              <select id="project-select" aria-label="프로젝트 선택 (36진수 AB 코드)"></select>
              <input id="project-title-input" type="text" maxlength="40" aria-label="게임 또는 프로젝트 제목" placeholder="게임·프로젝트 제목 (예: 아이언포지)">
              <button type="button" id="new-project-btn">+ 새 프로젝트</button>
            </div>
          </div>

          <div class="authoring-note-bar">
            <select id="request-note-select" aria-label="버전별 독립 요청서(.md) 선택"></select>
            <button type="button" id="new-request-note-btn">새 노트 추가</button>
            <a id="export-request-link" href="#" download class="btn-link-outline">요청서 .md 받기</a>
          </div>

          <div class="field">
            <div class="prose-label-row">
              <label for="request-prose-input">작성자 산문 요청서 (기획 의도, 만들고 싶은 게임·서비스 개념, 변경 지시를 형식 없이 입력)</label>
              <span id="request-rows-meta" class="mono prose-rows-meta">대화창 5줄 (꽉 차면 +5칸 자동 확장)</span>
            </div>
            <textarea id="request-prose-input" class="prose-dialog-textarea" rows="5" placeholder="형식 없이 편하게 적어 주세요. 예: 정방형 직교 타일 위에서 광산·제련소·기계공방을 벨트로 연결해 병목을 푸는 건설 시뮬레이션. 오프라인 세이브는 임시파일 SHA-256 체크섬으로 원자적 교체를 하고, 온라인 모드는 시야 밖 좌표를 패킷에서 제거한다. (00_개요 선택 시 00~06 7종 일괄 초안 생성, 개별 문서 선택 시 해당 문서 집중 작성 + 00 버전표 자동 갱신)"></textarea>
          </div>

          <div class="authoring-actions">
            <button type="button" id="execute-request-btn" class="btn-primary">AI 초안 생성 · 반영</button>
            <button type="button" id="temp-save-request-btn">임시저장</button>
            <button type="button" id="direct-replace-request-btn" class="btn-quiet" hidden>OX 없이 본문 즉시 교체</button>
            <span id="request-scope-hint" class="hint authoring-scope-hint">00_개요 선택 시 00~06 일괄 초안 생성</span>
          </div>

          <div id="request-linked-strip" class="linked-strip" hidden></div>

          <details id="memory-search-drawer" class="memory-search-drawer">
            <summary>1~3차 요청서 기억보관소 검색 (대화 기록 소실 시 요청서 + 연결된 00~06 기획서 구역 복원)</summary>
            <div class="memory-search-body">
              <form id="memory-search-form" class="memory-search-form">
                <input id="memory-query-input" type="text" placeholder="자연어 질문 그대로 입력 (예: 데이터 지문으로 변조 클라이언트 막기로 한 거 어디에 정했지?)">
                <label class="memory-scope-check">
                  <input id="memory-project-only" type="checkbox" checked>
                  <span>현재 프로젝트만</span>
                </label>
                <button type="submit" id="run-memory-search-btn" class="btn-primary">1~3차 기억 검색</button>
              </form>
              <div id="memory-search-results" class="memory-results"></div>
            </div>
          </details>
        </div>

        <div class="gauge-box">
          <div class="gauge-top">
            <span>문서 분량 · <span id="gauge-band">초안 단계 (4,000토큰 미만)</span></span>
            <span class="mono"><strong id="gauge-tokens">0 토큰</strong> · <span id="gauge-counts">검토 0 · 미결 0</span></span>
          </div>
          <div class="gauge-track"><div id="gauge-fill" class="gauge-fill" data-band="under"></div></div>
        </div>

        <div class="split-editor">
          <div class="author-left-col">
            <div class="suite-box">
              <div class="suite-box-head">
                <strong>현재 프로젝트 문서 묶음 (00~06)</strong>
                <span id="suite-project-badge" class="mono hint">AB=01</span>
              </div>
              <div id="project-suite-cards" class="suite-grid"></div>
            </div>

            <details id="guide-fields-drawer" class="guide-drawer" open>
              <summary>구역별 필수 체크 가이드 · 예시 문구</summary>
              <div class="guide-drawer-body">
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
            </details>
          </div>

          <div class="field editor-col">
            <!-- 파란 네모: 마크다운 원문 <-> 구문보기 문서 스위치 -->
            <div class="editor-head-bar">
              <label for="draft-md">기획서 본문 (<code># 제목</code>, <code>## 구역</code>, <code>- [ ] 코드 [P0]</code>)</label>
              <div class="view-mode-switch" role="tablist" aria-label="마크다운 원문 및 구문보기 전환">
                <button type="button" id="mode-raw-btn" class="mode-switch-btn" role="tab" aria-selected="true">마크다운 원문</button>
                <button type="button" id="mode-render-btn" class="mode-switch-btn" role="tab" aria-selected="false">구문보기 문서</button>
              </div>
            </div>
            <textarea id="draft-md" class="mono editor-textarea" rows="22"></textarea>
            <article id="doc-rendered-view" class="doc-rendered-view" aria-label="구문보기 문서 화면" hidden></article>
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
          <button type="button" class="subtab-btn" data-subtab="rendered" aria-selected="false">구문보기 문서</button>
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

        <div id="subtab-rendered" hidden>
          <article id="docs-rendered-box" class="doc-rendered-view"></article>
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
                <option value="gemini" selected>Gemini (AGY · Gemini CLI · API)</option>
                <option value="claude">Claude (Claude CLI · API)</option>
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
            <button type="button" id="refresh-brain-models" class="btn-quiet">API 모델 새로고침</button>
          </div>
        </div>

        <div id="ox-proposals-box"></div>
      </section>

      <!-- 4. 두뇌 API 키 · 통합 MCP 엔진 · 인증 팀원 관리 -->
      <section id="pane-mcp" class="card" hidden>
        <div class="card-head">
          <div>
            <h2>두뇌 · MCP 연결 관리</h2>
            <p>버전 업데이트 없이 서버 두뇌 API 키를 교체·차단하고, 기획서 통합 엔진과 인증된 팀원 계정을 관리합니다</p>
          </div>
          <span class="status-pill"><span class="dot" aria-hidden="true"></span><span id="mcp-endpoint-text">/mcp 연결됨</span></span>
        </div>

        <!-- A. 기획 패키지 통합 MCP 엔진 (11종 개별 실행 대신 패키지 단위로 일괄 적용) -->
        <div class="mcp-block">
          <div class="mcp-block-head">
            <h3>기획서 통합 MCP 엔진</h3>
            <p class="hint">문서 읽기, 00~06 양식 조회, 수치 충돌 검사, OX 결재 등록, 1~3차 요청서 기억검색 등 15종 내부 도구를 기획 패키지 단위로 묶어 한 번에 구동합니다.</p>
          </div>
          <div id="mcp-engine-list" class="engine-list"></div>
        </div>

        <!-- B. 오너 전용: 원격 격리 금고 API 키 관리 (팀원 계정에는 영역 자체가 비노출 · 백엔드 디스크 0바이트) -->
        <div id="owner-key-vault-block" class="mcp-block" hidden>
          <div class="mcp-block-head">
            <h3>원격 격리 두뇌 API 키 관리 (오너 전용)</h3>
            <p class="hint">입력한 키는 원격 암호화 금고로 바로 전송되며 이 백엔드 디스크에는 남지 않습니다. 호출 순간에만 메모리에 복호화한 뒤 0초 즉시 소거되며, 상태는 등록 · 미등록 · 확인불가로만 표시됩니다.</p>
          </div>

          <div class="vault-session-bar">
            <div>
              <strong id="vault-session-state">비활성 대기 (백엔드 메모리 비워짐)</strong>
              <span id="vault-storage-policy" class="hint mono vault-policy-sub">백엔드 디스크 0바이트 · 30분 무활동 시 세션 자동 대기</span>
            </div>
            <button type="button" id="purge-ram-btn">백엔드 메모리 즉시 비우기</button>
          </div>

          <div class="key-vault-grid">
            <div class="key-card">
              <div class="key-card-top">
                <div>
                  <strong>Gemini 두뇌 API 키</strong>
                  <span class="key-models-sub">Gemini 4 Carbon · Neon · Argon · Hydrogen</span>
                </div>
                <span id="gem-key-badge" class="tag pending">확인불가</span>
              </div>
              <p class="hint key-meta-line">원격 금고 격리 보관 · 키 문자열 비노출</p>
              <input id="gem-key-input" type="password" autocomplete="off" spellcheck="false" aria-label="새 Gemini API 키 입력" placeholder="새 Gemini API 키 입력 또는 재발급 키 등록">
              <div class="key-actions">
                <button type="button" id="gem-key-save" class="btn-primary">금고로 전송 저장</button>
                <button type="button" id="gem-key-toggle">연결 해제</button>
                <button type="button" id="gem-key-delete" class="btn-danger">키 삭제</button>
              </div>
            </div>

            <div class="key-card">
              <div class="key-card-top">
                <div>
                  <strong>Claude 두뇌 API 키</strong>
                  <span class="key-models-sub">Claude Fable 5.2 · Opus 5.5 · Sonnet 5.5 · Haiku 5.5</span>
                </div>
                <span id="cld-key-badge" class="tag pending">확인불가</span>
              </div>
              <p class="hint key-meta-line">원격 금고 격리 보관 · 키 문자열 비노출</p>
              <input id="cld-key-input" type="password" autocomplete="off" spellcheck="false" aria-label="새 Claude API 키 입력" placeholder="새 Claude API 키 입력 또는 재발급 키 등록">
              <div class="key-actions">
                <button type="button" id="cld-key-save" class="btn-primary">금고로 전송 저장</button>
                <button type="button" id="cld-key-toggle">연결 해제</button>
                <button type="button" id="cld-key-delete" class="btn-danger">키 삭제</button>
              </div>
            </div>
          </div>
        </div>

        <!-- C. 외부 CLI · 모바일 커넥터 연결 열쇠 (발급은 공통 · 일괄 차단은 오너 전용) -->
        <div class="mcp-block">
          <div class="mcp-block-head">
            <h3>외부 CLI · 내 PC 워커 연결 열쇠</h3>
            <p class="hint">폰이나 외부 PC의 CLI에서 브라우저 쿠키·캡차 없이 전용 열쇠 하나로 <code>/mcp</code> 주소에 접속합니다.</p>
          </div>
          <div class="row-actions">
            <button type="button" id="issue-mcp-token" class="btn-primary">전용 MCP 열쇠 발급</button>
            <button type="button" id="revoke-mcp-tokens" class="btn-danger" hidden>기존 발급 열쇠 일괄 차단</button>
            <span id="mcp-gen-label" class="mono hint mcp-gen-inline" hidden>활성 열쇠 세대 #0</span>
          </div>

          <div id="mcp-token-panel" class="mcp-token-panel" hidden>
            <div class="field">
              <div class="token-label-row">
                <label>발급된 전용 연결 열쇠 (외부 공유 금지)</label>
                <button type="button" id="hide-mcp-token-panel" class="btn-quiet">열쇠 화면 닫기</button>
              </div>
              <pre id="mcp-token-out" class="mono code-block"></pre>
            </div>
            <div class="field">
              <label>원격 MCP 등록 및 내 PC 로컬 CLI 워커 실행 명령</label>
              <pre id="mcp-cli-cmd" class="mono code-block"></pre>
            </div>
          </div>
        </div>

        <!-- D. 오너 전용: 데이터 탈취 감시 · IP 추적 로그 및 긴급 API 파기 -->
        <div id="owner-security-block" class="mcp-block" hidden>
          <div class="mcp-block-head">
            <h3>데이터 탈취 감시 · IP 추적 로그 및 긴급 파기 (오너 전용)</h3>
            <p class="hint">비인가 파일 탐색(<code>/.env</code>, <code>/data</code> 등)은 공격 IP를 자동 차단하고 백엔드 메모리를 비우며, 권한 우회나 다중 IP 집중 공격 시 원격 금고를 전면 폐쇄합니다.</p>
          </div>
          <div class="row-actions security-toolbar">
            <button type="button" id="shred-all-keys-btn" class="btn-danger">기존 API 키 전체 즉시 파기 + 열쇠 차단</button>
            <button type="button" id="toggle-lockdown-btn">금고 긴급 잠금</button>
            <button type="button" id="unban-ips-btn" hidden>차단 IP 해제</button>
            <span id="banned-ip-summary" class="mono hint mcp-gen-inline">차단된 공격 IP 0곳</span>
          </div>
          <ul id="security-incident-list" class="incident-list"></ul>
        </div>

        <!-- E. 폐쇄형 저장소 인증 팀원 관리 (오너만 추가·해제) -->
        <div class="mcp-block">
          <div class="mcp-block-head">
            <h3>인증된 팀원 계정 관리</h3>
            <p class="hint">외부 공개 가입은 잠겨 있으며, 인증된 팀원은 기획서 작업과 AI 검토만 함께 쓰고 서버 API 키 금고나 일괄 차단에는 접근할 수 없습니다.</p>
          </div>
          <ul id="team-member-list" class="team-list"></ul>
          <form id="add-team-form" class="team-add-form" hidden>
            <input id="team-email" type="email" inputmode="email" autocomplete="off" aria-label="추가할 팀원 이메일" placeholder="추가할 팀원 이메일" required>
            <input id="team-password" type="password" autocomplete="new-password" minlength="8" aria-label="팀원 초기 비밀번호" placeholder="초기 비밀번호 (8자 이상)" required>
            <button type="submit" class="btn-primary">인증 팀원 추가</button>
          </form>
          <p id="team-member-only-note" class="hint" hidden>현재 팀원 권한으로 접속 중입니다. 기획서 작성·검토와 본인 전용 MCP 열쇠 발급을 사용할 수 있습니다.</p>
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
