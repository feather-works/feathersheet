' Junta os positivos num vetor dinâmico com ReDim Preserve e escreve com Join.
'@dados A1 = 5
'@dados A2 = -2
'@dados A3 = 8
'@dados A4 = 0
'@dados A5 = 3
'@espera C1 = 5;8;3
'@espera C2 = 2
'@espera C3 = 0
'@espera C4 = 16
Sub Teste()
    Dim v() As Variant, n As Long, i As Long, total As Double
    n = 0
    For i = 1 To 5
        If Cells(i, 1).Value > 0 Then
            ReDim Preserve v(n)
            v(n) = Cells(i, 1).Value
            n = n + 1
        End If
    Next i
    Range("C1").Value = Join(v, ";")
    Range("C2").Value = UBound(v)
    Range("C3").Value = LBound(v)
    For i = LBound(v) To UBound(v)
        total = total + v(i)
    Next i
    Range("C4").Value = total
End Sub
