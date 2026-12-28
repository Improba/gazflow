# D1. Isolate the computational core

## Context

The 0.2.x solver depends on the server and process settings.

## Decision

The gazflow-core library receives inputs in memory and returns typed values. The server and parsers handle input and output.

## Consequences

L1 checks these boundaries by testing the source code and normal dependency graph.
