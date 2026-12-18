# 사전 계획 문서 인덱스 (docs/README.md)

이 폴더는 코드 구현 전 확정된 스펙 주도 설계 문서를 보관한다. 각 작업 세션은 맡은 모듈과 관련된 문서를 먼저 읽고 작업한다.

| 순서 | 문서 파일 | 목적 | 읽어야 할 시점 |
|---|---|---|---|
| 1 | [1_PRD.md](1_PRD.md) | 문제 정의, 사용자 흐름, Must 3 / Won't 5 경계 | 신규 기능 제안 및 범위 판단 시 |
| 2 | [2_TECH_SPEC.md](2_TECH_SPEC.md) | 순정 Rust 서버·WASM·볼트 격리·보안 8대 원칙·MCP 규격 | 백엔드·인증·스토리지·MCP 수정 시 |
| 3 | [3_WORK_UNITS.md](3_WORK_UNITS.md) | 독립 검증 가능한 모듈 단위(M1~M5) 분할 명세 | 새 세션에서 모듈 구현 착수 시 |
| 4 | [4_FINAL_CHECKLIST.md](4_FINAL_CHECKLIST.md) | 정상 흐름·비정상 입력·권한 침투·보안 최종 검수표 | 커밋 및 AWS 배포 직전 |
| 5 | [AWS_DEPLOY_FORGI.md](AWS_DEPLOY_FORGI.md) | `https://forgi.nators.app` AWS 컨테이너 배포 인계서 | 호스팅 환경변수 및 도메인 연결 시 |
| 6 | [ORTHOGONAL_ASSET_RECIPES.md](ORTHOGONAL_ASSET_RECIPES.md) | 클린룸 직교 타일 게임 에셋 10종 구조 프롬프트 규격 | 아트 파이프라인 및 에셋 시트 생성 시 |
