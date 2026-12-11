' Do While até a célula vazia e Do Until com contador; Loop While no fim.
'@dados A1 = 3
'@dados A2 = 4
'@dados A3 = 5
'@espera B1 = 12
'@espera B2 = 3
'@espera B3 = 64
'@espera B4 = 1
Sub Teste()
    Dim i As Long, soma As Long, n As Long, p As Long
    i = 1
    Do While Cells(i, 1).Value <> ""
        soma = soma + Cells(i, 1).Value
        i = i + 1
    Loop
    Range("B1").Value = soma
    Range("B2").Value = i - 1
    p = 1
    Do Until p >= 50
        p = p * 2
    Loop
    Range("B3").Value = p
    n = 0
    Do
        n = n + 1
    Loop While n < 1
    Range("B4").Value = n
End Sub
