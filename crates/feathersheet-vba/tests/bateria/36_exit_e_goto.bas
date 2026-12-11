' Exit For ao achar, Exit Do e GoTo para pular um trecho.
'@dados A1 = 4
'@dados A2 = 8
'@dados A3 = -1
'@dados A4 = 9
'@espera C1 = 3
'@espera C2 = 6
'@espera C3 = 
'@espera C4 = fim
Sub Teste()
    Dim i As Long, achou As Long, n As Long
    For i = 1 To 4
        If Cells(i, 1).Value < 0 Then
            achou = i
            Exit For
        End If
    Next i
    Range("C1").Value = achou
    Do
        n = n + 1
        If n > 5 Then Exit Do
    Loop
    Range("C2").Value = n
    If achou > 0 Then GoTo Pular
    Range("C3").Value = "não devia"
Pular:
    Range("C4").Value = "fim"
End Sub
