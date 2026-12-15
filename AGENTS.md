# AGENTS.md

## Overview
- .NET 10 / MonoGame 3.8.4 DesktopGL pong game (four-player, local + online). Solution: `src/net/Pong.sln`.
- Projects (all target `net10.0`): `src/net/Core/Core.csproj` (shared model/state/network types, referenced by others), `src/net/Pong/PongGame.csproj` (MonoGame client, `WinExe`), `src/net/Server/Server.csproj` (ASP.NET Core SignalR server), `src/net/Tests/Tests.csproj` (NUnit tests).
- Main code namespaces are mostly `MyGame` (client) / `Server` (server). Shared state types live in `Core` (e.g. `ServerClient`, `LevelState`, `PongPlayerState`).

## Build / run (verified)
- Build projects individually (works): `dotnet build src/net/Core/Core.csproj`, `dotnet build src/net/Pong/PongGame.csproj`, `dotnet build src/net/Server/Server.csproj`.
- Run client (opens a window): `dotnet run --project src/net/Pong/PongGame.csproj`.
- Run server: `dotnet run --project src/net/Server/Server.csproj` (SignalR hub mapped at `/GameHub` in `src/net/Server/Startup.cs`).
- `src/net/Pong.sln` currently has stale project paths (`src\net\...` prefixes) and `dotnet build src/net/Pong.sln` fails as-is. `src/net/Tests/Tests.csproj` also has stale `ProjectReference` paths (`..\src\net\...`); fix those paths before relying on solution/test-project builds.

## Tests
- Framework: NUnit 3 + FluentAssertions + AutoFixture.AutoMoq; server integration tests use `Microsoft.AspNetCore.TestHost` (`TestServer` + `Startup`). See `src/net/Tests/ServerTests.cs`.
- Run all tests (after fixing `Tests.csproj` refs): `dotnet test src/net/Tests/Tests.csproj`.
- Run a single test: `dotnet test src/net/Tests/Tests.csproj --filter "FullyQualifiedName~ServerTests.SendMove_Should_Be"`.

## Repo-specific gotchas
- MonoGame content pipeline is configured via `src/net/Pong/Content/Content.mgcb` (built by `MonoGame.Content.Builder.Task`); asset/content changes go through the content project, not just loose files.
- `ServerClient` (`src/net/Core/ServerClient.cs`) hardcodes the online endpoint to `https://localhost:44397/GameHub` and uses Newtonsoft JSON SignalR protocol; keep client/server protocol changes in sync (`Core` + `Server/GameHub.cs` + client call sites).
- `src/net/Pong/game.json` is a runtime save-state file present in the source tree; avoid treating it as hand-authored config.
- `src/rust/` is currently empty. There is no CI/lint/format config in the repo; follow existing C# style in the touched area.
