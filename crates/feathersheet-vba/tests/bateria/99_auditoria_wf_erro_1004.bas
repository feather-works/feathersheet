' Auditoria: WorksheetFunction.Match/VLookup sem achar param com o erro 1004 (Application.Match não para).
'@dados A1 = Ana | 10
'@dados A2 = Bia | 20
'@espera D1 = 1004
'@espera D2 = 1004
'@espera D3 = 3
'@espera D4 = -3
Sub Teste()
    Dim p As Variant
    On Error Resume Next
    p = WorksheetFunction.Match("Zé", Range("A1:A2"), 0)
    Range("D1").Value = Err.Number
    Err.Clear
    p = WorksheetFunction.VLookup("Zé", Range("A1:B2"), 2, False)
    Range("D2").Value = Err.Number
    Err.Clear
    On Error GoTo 0
    Range("D3").Value = Application.Round(2.5, 0)
    Range("D4").Value = WorksheetFunction.Round(-2.5, 0)
End Sub
