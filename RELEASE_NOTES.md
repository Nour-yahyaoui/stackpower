# StackPower v0.3.0-alpha.1

**Pre-release — not production-ready. Use fictional data only.**

This self-hosted, single-user milestone adds a local knowledge-agent flow for explicitly selected uploaded text, Markdown and CSV sources. It retrieves bounded excerpts with source links and line numbers. If configured, a model can answer using the reviewed excerpts only after explicit per-request approval; outputs and citations are unverified. Local knowledge mode is opt-in, requires a loopback bind, checks browser origins, and does not provide user authentication.

The worker's PDF/XLSX output, saved memory, demo sources and PostgreSQL are not searched by this flow. It is keyword retrieval, not a complete semantic index. The state and worker files remain unencrypted, and prompt-injection resistance is not guaranteed. Live external models and production deployment are not validated. See the README for setup, privacy details and the remaining production gates.
