' Caractere a caractere com Mid, Asc, Chr, LCase, Left/Right e vbLf.
'@espera A1 = 3
'@espera A2 = 65
'@espera A3 = B
'@espera A4 = 3
'@espera A5 = pla-lha
Sub Teste()
    Dim s As String, i As Long, n As Long
    s = "Abacate"
    For i = 1 To Len(s)
        If InStr("aeiou", LCase(Mid(s, i, 1))) > 0 Then n = n + 1
    Next i
    Range("A1").Value = n - 1
    Range("A2").Value = Asc("A")
    Range("A3").Value = Chr(66)
    Range("A4").Value = Len("a" & vbLf & "b")
    Range("A5").Value = Left("planilha", 3) & "-" & Right("planilha", 3)
End Sub
