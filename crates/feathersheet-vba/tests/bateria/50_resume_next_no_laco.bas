' Resume Next dentro de um laço: a linha com divisor zero é pulada e o laço continua.
'@dados A1 = 2
'@dados A2 = 0
'@dados A3 = 3
'@espera B1 = 3
'@espera B2 = 
'@espera B3 = 2
'@espera C1 = 1
Sub Teste()
    Dim i As Long, erros As Long
    On Error GoTo Trata
    For i = 1 To 3
        Cells(i, 2).Value = 6 / Cells(i, 1).Value
    Next i
    Range("C1").Value = erros
    Exit Sub
Trata:
    erros = erros + 1
    Resume Next
End Sub
