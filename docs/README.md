# 사전 계획 및 운영 문서 인덱스 (docs/README.md)

이 폴더는 설계 명세, 서버 보안 격리 및 두뇌 CLI 연결 절차, 향후 확장 연구 문서를 보관한다.

| 순서 | 문서 파일 | 목적 | 읽어야 할 시점 |
|---|---|---|---|
| 1 | [1_PRD.md](1_PRD.md) | 문제 정의, 사용자 흐름, Must 4 / Won't 5 경계 | 신규 기능 제안 및 범위 판단 시 |
| 2 | [2_TECH_SPEC.md](2_TECH_SPEC.md) | 순정 Rust 서버·WASM·폐쇄형 격리·듀얼 브레인·MCP 규격 | 백엔드·인증·저장소·MCP 수정 시 |
| 3 | [3_WORK_UNITS.md](3_WORK_UNITS.md) | 독립 검증 가능한 모듈 단위(M1~M5) 분할 명세 | 새 세션에서 모듈 구현 착수 시 |
| 4 | [4_FINAL_CHECKLIST.md](4_FINAL_CHECKLIST.md) | 정상 흐름·비정상 입력·권한 침투·보안 최종 점검표 | 커밋 및 서버 배포 직전 |
| 5 | [AWS_BRAIN_CLI_SETUP.md](AWS_BRAIN_CLI_SETUP.md) | 서버 외부 키 격리 및 Gemini · Claude CLI/API 등록 절차 | 운영 서버에 두뇌 모듈 연결 시 |
| 6 | [AWS_DEPLOY_FORGI.md](AWS_DEPLOY_FORGI.md) | `https://forgi.nators.app` 컨테이너·환경변수 배포 안내 | 도메인 및 컨테이너 기동 시 |
| 7 | [ORTHOGONAL_ASSET_RECIPES.md](ORTHOGONAL_ASSET_RECIPES.md) | 직교 타일 게임 에셋 10종 구조 프롬프트 규격 | 타일 아트 시트 프롬프트 조합 시 |
| 8 | [ROADMAP_RESEARCH.md](ROADMAP_RESEARCH.md) | 진입 장벽 해소·상용 확장 4대 대안 및 6대 기술 고도화 연구 | 차기 버전 설계 및 사업화 검토 시 |
