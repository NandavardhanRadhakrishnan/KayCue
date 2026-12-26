<?php

require 'vendor/autoload.php';

$kaycue = new KayCue\KayCue(['T' => ['columns' => ['id' => 'long']]]);
$query = $kaycue->forUser(['T' => ['where' => ['id' => 42]]])->compile('T', 'postgres');
if ($query->params !== [42]) {
    throw new Exception($query->sql);
}
echo "PHP works.\n";
