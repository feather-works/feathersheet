' Laços aninhados: tabuada 9 × 9 e soma da diagonal.
'@espera A1 = 1
'@espera E3 = 15
'@espera I9 = 81
'@espera K1 = 285
Sub Teste()
    Dim i As Integer, j As Integer, diag As Long
    For i = 1 To 9
        For j = 1 To 9
            Cells(i, j).Value = i * j
            If i = j Then diag = diag + Cells(i, j).Value
        Next j
    Next i
    Range("K1").Value = diag
End Sub
