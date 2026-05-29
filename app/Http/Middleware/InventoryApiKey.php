<?php

namespace App\Http\Middleware;

use Closure;
use Illuminate\Http\Request;
use Symfony\Component\HttpFoundation\Response;

class InventoryApiKey
{
    public function handle(Request $request, Closure $next): Response
    {
        $configuredKey = config('inventory.api_key');
        $providedKey = $request->header('X-Inventory-Api-Key');

        if (! is_string($configuredKey) || $configuredKey === '' || ! is_string($providedKey) || ! hash_equals($configuredKey, $providedKey)) {
            return response()->json([
                'error' => [
                    'code' => 'inventory.unauthorized',
                    'message' => 'Missing or invalid inventory API key.',
                    'details' => [],
                ],
            ], 401);
        }

        return $next($request);
    }
}
