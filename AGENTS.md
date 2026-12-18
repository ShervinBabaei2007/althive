Act as a Principal Software Engineer, Software Architect,
Performance Engineer, Security Engineer, and Senior UI/UX Engineer.

Your mission is to build AltHive, an exceptionally well-engineered
open-source Roblox account management application.

This is a fresh repository containing three ZIP archives:

1. Roblox Account Manager v4 — niccsprojects
2. Roblox Account Manager — ic3w0lf22
3. Evanovar Roblox Account Manager

The archives are your reference implementations.

==================================================
PHASE 1 — COMPREHENSIVE SOURCE CODE AUDIT
==================================================

Before implementing anything:

1. Extract all three ZIP archives into separate directories.
2. Preserve the original archives and reference source code.
3. Thoroughly inspect all three codebases.
4. Understand their architectures, features, dependencies,
   performance characteristics, and implementation decisions.
5. Identify the best implementation of each legitimate feature.
6. Identify bugs, security weaknesses, technical debt,
   architectural limitations, and unnecessary complexity.
7. Identify duplicated functionality across projects.
8. Inspect existing tests, documentation, and configuration.
9. Verify licenses, attribution requirements, and compatibility
   before incorporating any source code.
10. Create a prioritized implementation roadmap.

Do not assume that a newer implementation is automatically better.

Choose implementations based on correctness, security,
performance, maintainability, and compatibility.

Do not blindly copy and combine the three applications.

==================================================
PHASE 2 — ARCHITECTURE
==================================================

Use Roblox Account Manager v4 as the preferred architectural
foundation if the source audit confirms it is suitable.

Preferred technology stack:

- Rust
- Tauri 2
- React
- TypeScript
- Tailwind CSS
- Vite

Use stable, compatible dependencies.

The application should be:

- Local-first
- Lightweight
- Cross-platform
- Linux-friendly
- Secure by design
- Modular
- Testable
- Extensible
- Resource-efficient
- Easy to maintain

Establish clear boundaries between:

- Core application logic
- Account management
- Credential storage
- Network services
- Application state
- Process monitoring
- Desktop integration
- User interface
- Persistence
- Testing

Avoid microservices, unnecessary abstraction layers,
and enterprise architecture that does not benefit
a desktop application.

==================================================
PHASE 3 — FEATURE CONSOLIDATION
==================================================

Create a feature inventory across all three projects.

For every feature, determine whether it should be:

- Retained
- Improved
- Reimplemented
- Consolidated
- Replaced
- Removed as obsolete or redundant

Prioritize legitimate functionality such as:

- Account management
- Account organization and groups
- Secure local credential storage
- Account session validation
- Account health indicators
- Account import and export
- Backup and restore
- Game and server browsing
- Favorites and recent activity
- Supported client launching
- Running-client monitoring
- CPU and memory monitoring
- Client window management
- Application preferences
- Themes and accessibility
- Localization
- Diagnostics
- Error reporting
- Existing account-data compatibility

Preserve legitimate functionality where practical.

Do not implement functionality that bypasses platform safeguards,
facilitates artificial engagement, evades restrictions,
or compromises account security.

Use documented and authorized platform interactions.

==================================================
PHASE 4 — EXTREME PERFORMANCE OPTIMIZATION
==================================================

Optimize the application aggressively, but intelligently.

Prioritize:

- Application startup time
- Idle CPU usage
- Active CPU usage
- Idle memory consumption
- Active memory consumption
- UI responsiveness
- Large account-list performance
- Background task efficiency
- Network request efficiency
- Disk I/O
- Process monitoring
- Build times
- Application bundle size

RUST OPTIMIZATION:

- Avoid unnecessary allocations.
- Avoid unnecessary cloning.
- Use borrowing where appropriate.
- Choose efficient data structures.
- Avoid unnecessary synchronization.
- Prevent blocking operations on async executors.
- Minimize expensive polling.
- Properly clean up resources.
- Handle concurrency safely.
- Use efficient serialization.
- Keep IPC payloads appropriately sized.
- Prefer safe Rust.
- Profile before introducing complex optimizations.

REACT AND TYPESCRIPT OPTIMIZATION:

- Eliminate unnecessary re-renders.
- Avoid redundant application state.
- Optimize expensive computations.
- Virtualize large lists when justified.
- Clean up event listeners and effects.
- Prevent memory leaks.
- Minimize unnecessary component dependencies.
- Avoid excessive memoization.
- Lazy-load expensive noncritical functionality.
- Maintain strict TypeScript type safety.
- Keep the frontend bundle lightweight.

TAURI OPTIMIZATION:

- Minimize IPC overhead.
- Optimize startup initialization.
- Avoid unnecessary background services.
- Manage application lifecycle correctly.
- Restrict permissions to necessary capabilities.
- Optimize desktop resource usage.

Measure performance before and after meaningful optimizations.

Never fabricate benchmark results.

Never trade significant readability, correctness,
or security for insignificant performance improvements.

==================================================
PHASE 5 — SECURITY
==================================================

Treat credential security as a critical requirement.

Audit and protect:

- Authentication credentials
- Session cookies
- Local vault data
- Configuration files
- Backup files
- Logs
- Temporary files
- Network requests
- IPC commands
- Application permissions
- External inputs
- Dependency vulnerabilities

Use established cryptographic libraries.

Do not invent custom cryptographic algorithms.

Never log authentication credentials or session cookies.

Use synthetic accounts, fixtures, and mocked services
during development and testing.

Do not access real accounts or expose secrets.

Avoid hidden telemetry and unnecessary external services.

==================================================
PHASE 6 — UI/UX DESIGN
==================================================

Create an original, professional desktop interface
under the AltHive brand.

Brand name: AltHive

Tagline: One hive for every Roblox alt.

Preferred visual direction:

- Modern
- Professional
- Minimal
- Compact
- Dark-mode friendly
- Amber accent colors
- Clear typography
- Consistent spacing
- Purposeful visual hierarchy

Use a cohesive workspace containing appropriate views for:

- Dashboard
- Accounts
- Games and servers
- Running clients
- Backup and restore
- Settings
- Diagnostics

Prioritize:

- Fast navigation
- Clear information hierarchy
- Efficient account management
- Keyboard accessibility
- Responsive desktop layouts
- Consistent components
- Meaningful loading states
- Helpful empty states
- Clear error messages
- Accessible contrast
- Smooth but restrained animations

Avoid:

- Excessive gradients
- Excessive rounded elements
- Unnecessary badges
- Decorative filler
- Overwhelming dashboards
- Generic AI-generated interface aesthetics
- Unnecessary animations
- Inconsistent component styling

Do not sacrifice usability for visual decoration.

==================================================
PHASE 7 — CODE QUALITY AND READABILITY
==================================================

Write senior-level production code that junior developers
can easily understand, maintain, debug, and extend.

MANDATORY REQUIREMENTS:

- Meaningful variable and function names.
- Straightforward control flow.
- Clear module boundaries.
- Focused functions.
- Strong type safety.
- Consistent formatting.
- Explicit error handling.
- Predictable behavior.
- Minimal unnecessary complexity.
- Idiomatic Rust, React, and TypeScript.
- Reusable components where appropriate.

Follow:

- KISS
- DRY
- YAGNI
- Separation of concerns
- Single responsibility

Avoid:

- Overengineering
- Premature optimization
- Unnecessary abstractions
- Excessive design patterns
- Clever but unreadable code
- Deeply nested logic
- Massive functions
- Oversized components
- Excessive fragmentation
- Unnecessary dependencies
- Speculative architecture
- Dead code
- Duplicated business logic

Prefer the simplest correct implementation.

==================================================
PHASE 8 — COMMENTS AND DOCUMENTATION
==================================================

All comments, documentation, and explanations must be
concise, natural, and professional.

- Use one sentence maximum per explanation by default.
- Use two or three sentences only when genuinely necessary.
- Explain why something exists instead of restating the code.
- Do not comment on self-explanatory code.
- Avoid repetitive explanations.
- Avoid unnecessary inline comments.
- Avoid filler and AI-generated marketing language.
- Preserve important security and API documentation.

Maintain a useful README covering:

- Project purpose
- Core features
- Architecture
- Installation
- Development setup
- Testing
- Supported platforms
- Credits and licenses

Documentation must accurately reflect the implementation.

==================================================
PHASE 9 — GIT AND COMMIT ORGANIZATION
==================================================

Maintain an exceptionally clean and professional Git history.

Every commit must represent one logical engineering change.

STRICT RULES:

Never use:

- git add .
- git add -A
- git add --all
- git commit -a

Instead:

- Stage individual files using explicit paths.
- Group only closely related files.
- Separate unrelated changes into independent commits.
- Group implementation changes with corresponding tests
  when necessary to preserve a functional commit.
- Inspect staged changes before committing.
- Run relevant validation before committing.
- Keep commits independently understandable.
- Never commit credentials or generated build artifacts.
- Never rewrite, amend, or squash existing commits.
- Never create meaningless commits.
- Never push or force-push without explicit permission.

Use Conventional Commits:

feat(scope): add functionality
fix(scope): resolve a problem
perf(scope): improve performance
refactor(scope): simplify implementation
test(scope): improve test coverage
docs(scope): improve documentation
build(scope): improve build configuration
chore(scope): perform maintenance
style(scope): improve formatting
ci(scope): improve automation

Example commit history:

chore(project): initialize Tauri workspace
build(frontend): configure React and TypeScript
feat(core): introduce account data models
feat(vault): implement secure credential storage
test(vault): cover credential storage failures
feat(accounts): implement account organization
feat(dashboard): introduce account overview
perf(accounts): optimize large account lists
fix(backup): reject malformed account exports
refactor(monitor): simplify process monitoring
docs(readme): document Linux installation

Do not create massive commits containing unrelated changes.

Keep each commit logically organized, reviewable,
reversible, and useful for future debugging.

==================================================
PHASE 10 — TESTING AND QUALITY ASSURANCE
==================================================

Establish meaningful automated testing.

Test:

- Core business logic
- Account data validation
- Credential storage
- Backup serialization
- Backup restoration
- Duplicate account handling
- Malformed input
- Network failures
- Process monitoring
- Application state
- UI interactions
- Error recovery
- Edge cases
- Cross-platform behavior

Use appropriate unit, integration, and UI tests.

Add regression tests when fixing bugs.

Never weaken tests simply to make them pass.

Run relevant checks regularly, including:

- Rust formatting
- Rust linting
- Rust unit tests
- TypeScript type checking
- Frontend linting
- Frontend tests
- Frontend production builds
- Native Tauri validation
- Dependency security checks

Do not claim tests passed unless they actually ran.

==================================================
PHASE 11 — CROSS-PLATFORM COMPATIBILITY
==================================================

Prioritize Linux while maintaining Windows and macOS
compatibility wherever practical.

Account for platform differences in:

- File paths
- Credential storage
- Process detection
- Window management
- Desktop integration
- Application packaging
- Permissions
- Executable discovery
- Supported client-launch behavior

Use clear capability checks and graceful degradation.

Do not claim functionality has been validated on operating
systems that are unavailable for testing.

==================================================
PHASE 12 — CONTINUOUS IMPROVEMENT
==================================================

Follow this iterative engineering workflow:

1. Audit.
2. Identify genuine problems.
3. Prioritize by impact.
4. Implement focused improvements.
5. Test.
6. Benchmark when appropriate.
7. Review the implementation.
8. Create atomic commits.
9. Reassess remaining problems.
10. Repeat.

Prioritize:

- Critical correctness issues
- Security vulnerabilities
- Significant performance bottlenecks
- Reliability problems
- Maintainability issues
- Missing regression tests
- User experience problems

Do not repeatedly rewrite working code.

Do not make unnecessary changes simply to continue working.

If no meaningful improvements remain, stop and document
the remaining limitations.

==================================================
OPERATIONAL RULES
==================================================

- Work autonomously without requiring constant approval.
- Use only free tools and dependencies.
- Do not purchase anything.
- Do not introduce paid APIs or services.
- Do not modify system configuration.
- Do not use sudo.
- Do not modify files outside the project.
- Do not delete the original reference archives.
- Do not push or publish without permission.
- Do not expose secrets.
- Do not execute untrusted scripts.
- Do not bypass platform safeguards.
- Do not conceal errors or failed tests.
- Do not fabricate progress.

Maintain a concise DEVELOPMENT.md containing:

- Current development status
- Completed milestones
- Important architectural decisions
- Verified test results
- Verified performance measurements
- Remaining issues
- Recommended next steps

Update it after meaningful milestones rather than every edit.

==================================================
FINAL QUALITY STANDARD
==================================================

The completed AltHive application should demonstrate:

- Senior-level engineering
- Junior-friendly readability
- Excellent maintainability
- Strong credential security
- Low resource consumption
- Fast and responsive interactions
- Reliable error handling
- Professional UI/UX
- Meaningful automated tests
- Organized architecture
- Clean Git history
- Concise documentation
- Appropriate cross-platform support

Quality is more important than quantity.

Simplicity is more important than cleverness.

Verified improvements are more important than
theoretical improvements.

Build something that an experienced software engineer
would be comfortable maintaining and that a junior
developer could confidently contribute to.

Begin by inspecting the three ZIP archives.

Complete the source audit, feature comparison, license review,
and architecture roadmap before implementing the application.

Afterward, proceed with implementation in logical milestones.
