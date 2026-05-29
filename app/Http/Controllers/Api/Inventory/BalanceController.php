<?php

namespace App\Http\Controllers\Api\Inventory;

use App\Services\Inventory\BalanceQuery;
use Illuminate\Http\JsonResponse;
use Illuminate\Http\Request;

class BalanceController extends BaseInventoryController
{
    public function index(Request $request, BalanceQuery $query): JsonResponse
    {
        return response()->json($query->search($this->tenant($request), $request->query()));
    }
}
