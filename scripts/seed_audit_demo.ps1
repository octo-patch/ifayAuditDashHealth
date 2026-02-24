param(
  [string]$ApiBase = "http://127.0.0.1:8090",
  [string]$TenantId = "clinic_ai"
)

$ErrorActionPreference = "Stop"

function Invoke-IfayPost {
  param(
    [string]$Path,
    [object]$Body
  )
  return Invoke-RestMethod -Method Post -Uri "$ApiBase$Path" -ContentType "application/json" -Body ($Body | ConvertTo-Json -Depth 8)
}

function Invoke-IfayGet {
  param(
    [string]$Path,
    [hashtable]$Query = @{}
  )

  $builder = [System.UriBuilder]::new("$ApiBase$Path")
  if ($Query.Count -gt 0) {
    $pairs = @()
    foreach ($entry in $Query.GetEnumerator()) {
      $key = [System.Uri]::EscapeDataString([string]$entry.Key)
      $value = [System.Uri]::EscapeDataString([string]$entry.Value)
      $pairs += "$key=$value"
    }
    $builder.Query = ($pairs -join "&")
  }

  return Invoke-RestMethod -Method Get -Uri $builder.Uri.AbsoluteUri
}

Write-Host "Seeding IFAY audit demo against $ApiBase for tenant $TenantId ..."

$modelBytes = [System.Text.Encoding]::UTF8.GetBytes("ifay-demo-model-v1-healthcare")
$modelBase64 = [Convert]::ToBase64String($modelBytes)

$registerBody = @{
  tenant_id = $TenantId
  model_name = "Healthcare Triage Risk Demo"
  numeric_precision_digits = 128
  model_bytes_base64 = $modelBase64
}

$register = Invoke-IfayPost -Path "/models/register" -Body $registerBody

$scoreBody = @{
  tenant_id = $TenantId
  model_id = $register.model_id
  actor_id = "svc:triage-api"
  actor_role = "clinical_service"
  source_system = "ehr_triage_gateway"
  request_id = "req-$([DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds())"
  purpose_of_use = "acute_triage_risk_scoring"
  patient_pseudonym = "ptn-8bf21"
  encounter_id = "enc-2026-02-21-8831"
  order_id = "ord-772941"
  policy_version = "healthcare_audit_policy_v2"
  consent_status = "documented"
  reviewer_id = "qa-compliance-17"
  inputs = @{
    age = 59
    heart_rate = 121
    spo2 = 91
    consent = $true
    consent_status = "documented"
    complaint = "shortness_of_breath"
  }
}

$score = Invoke-IfayPost -Path "/score" -Body $scoreBody
$decisionId = [string]$score.decision_id

$detail = Invoke-IfayGet -Path "/decisions/$decisionId" -Query @{ tenant_id = $TenantId }
$replay = Invoke-IfayGet -Path "/replay/$decisionId" -Query @{ tenant_id = $TenantId }
$audit = Invoke-IfayGet -Path "/audit/$decisionId" -Query @{ tenant_id = $TenantId }

Write-Host ""
Write-Host "Seed complete"
Write-Host "Model ID:          $($register.model_id)"
Write-Host "Decision ID:       $decisionId"
Write-Host "Triggered By:      $($detail.summary.triggered_by)"
Write-Host "Compliance Status: $($detail.summary.compliance_status)"
Write-Host "Consent Status:    $($detail.summary.consent_status)"
Write-Host "Replay Match:      $($replay.deterministic_match)"
Write-Host "Was Altered:       $($audit.was_altered)"
Write-Host ""
Write-Host "API URLs"
Write-Host "- $ApiBase/decisions/$decisionId?tenant_id=$($TenantId)"
Write-Host "- $ApiBase/replay/$decisionId?tenant_id=$($TenantId)"
Write-Host "- $ApiBase/audit/$decisionId?tenant_id=$($TenantId)"
Write-Host ""
Write-Host "UI URLs"
Write-Host "- http://localhost:3000"
Write-Host "- http://localhost:3000/decisions"
Write-Host "- http://localhost:3000/decisions/$decisionId"
Write-Host "- http://localhost:3000/audit?decision_id=$decisionId"
