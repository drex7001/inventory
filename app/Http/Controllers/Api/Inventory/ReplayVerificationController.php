<?php

namespace App\Http\Controllers\Api\Inventory;

use App\Http\Requests\Inventory\ReplayVerifyRequest;
use App\Services\Inventory\ReplayVerifier;
use Illuminate\Http\JsonResponse;

class ReplayVerificationController extends BaseInventoryController
{
    public function store(ReplayVerifyRequest $request, ReplayVerifier $verifier): JsonResponse
    {
        return response()->json([
            'data' => $verifier->verify(
                tenant: $this->tenant($request),
                skuCode: $request->input('sku_code'),
                locationCode: $request->input('location_code'),
            ),
            'meta' => [],
        ]);
    }
}
