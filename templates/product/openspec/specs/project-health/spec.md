# project-health Specification

## Purpose
Check that the web client can reach its backend without user data.

## Requirements

### Requirement: Health check
The client SHALL report a successful connection only after its own product returns a positive response.

#### Scenario: Success
- **WHEN** GET /api/health returns 200, ok=true, and product=__PRODUCT__
- **THEN** the interface displays “API available”

#### Scenario: Failure and retry
- **WHEN** the connection drops or the product identifier differs
- **THEN** the interface displays an error and allows another check
