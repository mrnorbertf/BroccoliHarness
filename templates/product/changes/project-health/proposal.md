# Check __PRODUCT__ connectivity

## Goal

As a developer I want to confirm that the web client can reach its own local API before I build a feature.

## Why

A running server on the expected port could belong to another project.

## Approach

Check both health and product identity without reading user data. See the [technical design](design.md) and [interaction](ux.md).

### Scenario: Success

When the API reports a healthy __PRODUCT__ instance, show “API available”.

### Scenario: Failure and retry

When the connection drops or the product differs, explain the failure and allow another check.
