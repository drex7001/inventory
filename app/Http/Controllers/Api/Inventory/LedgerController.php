<?php

namespace App\Http\Controllers\Api\Inventory;

use App\Services\Inventory\LedgerQuery;
use Illuminate\Http\JsonResponse;
use Illuminate\Http\Request;

class LedgerController extends BaseInventoryController
{
    public function index(Request $request, LedgerQuery $query): JsonResponse
    {
        return response()->json($query->search($this->tenant($request), $request->query()));
    }
}
