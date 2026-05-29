<?php

namespace App\Http\Middleware;

use App\Models\Inventory\Tenant;
use Closure;
use Illuminate\Http\Request;
use Symfony\Component\HttpFoundation\Response;

class ResolveInventoryTenant
{
    public function handle(Request $request, Closure $next): Response
    {
        $tenantCode = $request->header('X-Tenant-Code');

        if (! is_string($tenantCode) || trim($tenantCode) === '') {
            return $this->notFound();
        }

        $tenant = Tenant::query()
            ->where('code', $tenantCode)
            ->where('status', 'active')
            ->first();

        if (! $tenant) {
            return $this->notFound();
        }

        $request->attributes->set('inventory_tenant', $tenant);

        return $next($request);
    }

    private function notFound(): Response
    {
        return response()->json([
            'error' => [
                'code' => 'inventory.tenant_not_found',
                'message' => 'Inventory tenant was not found.',
                'details' => [],
            ],
        ], 404);
    }
}
