' Dictionary: contagem por d(k) = d(k) + 1 (cria a chave), CompareMode texto, Keys/Items, Remove e Join das chaves.
'@dados A1 = sp
'@dados A2 = RJ
'@dados A3 = SP
'@dados A4 = mg
'@dados A5 = rj
'@espera C1 = 2
'@espera C2 = 2
'@espera C3 = 3
'@espera C4 = sp;RJ
'@espera C5 = 5
'@espera C6 = FALSE
Sub Teste()
    Dim d As Object, i As Long, k As Variant, total As Long
    Set d = CreateObject("Scripting.Dictionary")
    d.CompareMode = vbTextCompare
    For i = 1 To 5
        d(Cells(i, 1).Value) = d(Cells(i, 1).Value) + 1
    Next i
    Range("C1").Value = d("SP")
    Range("C2").Value = d.Item("rj")
    Range("C3").Value = d.Count
    d.Remove "MG"
    Range("C4").Value = Join(d.Keys, ";")
    For Each k In d.Keys
        total = total + d(k)
    Next k
    Range("C5").Value = total + d.Count - 1
    Range("C6").Value = d.Exists("mg")
End Sub
