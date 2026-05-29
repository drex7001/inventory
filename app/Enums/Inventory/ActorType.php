<?php

namespace App\Enums\Inventory;

enum ActorType: string
{
    case User = 'user';
    case System = 'system';
    case Integration = 'integration';
    case Migration = 'migration';
}
