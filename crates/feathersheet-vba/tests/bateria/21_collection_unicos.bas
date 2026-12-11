' Valores únicos com Collection e On Error Resume Next (a chave repetida dá erro e é ignorada).
'@dados A1 = SP
'@dados A2 = RJ
'@dados A3 = SP
'@dados A4 = MG
'@dados A5 = RJ
'@espera C1 = SP
'@espera C2 = RJ
'@espera C3 = MG
'@espera D1 = 3
'@espera D2 = RJ
'@espera D3 = 2
Sub Teste()
    Dim unicos As New Collection, c As Range, item As Variant, i As Long
    On Error Resume Next
    For Each c In Range("A1:A5")
        unicos.Add c.Value, CStr(c.Value)
    Next c
    On Error GoTo 0
    i = 1
    For Each item In unicos
        Cells(i, 3).Value = item
        i = i + 1
    Next item
    Range("D1").Value = unicos.Count
    Range("D2").Value = unicos(2)
    unicos.Remove 1
    Range("D3").Value = unicos.Count
End Sub
