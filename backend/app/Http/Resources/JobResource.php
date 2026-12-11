<?php

namespace App\Http\Resources;

use Illuminate\Http\Request;
use Illuminate\Http\Resources\Json\JsonResource;

/**
 * Canonical serialization for a single job listing.
 *
 * Backward-compatible by construction: toArray() delegates to the model's
 * own array form (attributes + appends such as lifecycle_status, plus any
 * eager-loaded relations like `source`), so wrapping a job in this
 * resource produces exactly the JSON the endpoints returned before —
 * the envelope harmonization is structural (one documented shape via
 * docs/openapi.yaml) rather than a wire-format change.
 *
 * Deliberately NOT applied to the paginated index/recommended endpoints:
 * their LengthAwarePaginator envelope ({current_page, data, ...}) is what
 * the SPA consumes today, and changing it would break the frontend.
 * Those shapes are documented as-is in the OpenAPI spec.
 */
class JobResource extends JsonResource
{
    /**
     * @return array<string, mixed>
     */
    public function toArray(Request $request): array
    {
        return $this->resource->toArray();
    }
}
