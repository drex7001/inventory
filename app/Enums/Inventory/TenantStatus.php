<?php

namespace App\Enums\Inventory;

enum TenantStatus: string
{
    case Active = 'active';
    case Disabled = 'disabled';
}
