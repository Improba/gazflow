# D8. Retain options for each calculation

## Context

A global setting can change the results of concurrent requests.

## Decision

Model and solver options accompany the request and are copied into the ModelStamp.

## Consequences

The result reports the effective options, volume references and data fingerprints.
